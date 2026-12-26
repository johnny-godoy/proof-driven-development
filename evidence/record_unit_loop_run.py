"""Record the driver while it takes one unit from its file to the finished code.

    cargo build --locked -p pdd-driver
    python3 evidence/record_unit_loop_run.py target/debug/pdd /tmp/unit.json

It makes a small project in a temporary directory, types `pdd run`, answers the one question, merges and approves the
statements, and types `pdd run` again after each of them. The agent is a stand-in and the checks are small scripts
(driver/tests/fixtures/unit/). Everything in the output comes from the driver: the states from its files in plan/ops/, the
texts from what the commands print.
`evidence/make_unit_loop_video.mjs` turns the output into a video.
"""

import json
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

FIXTURES = Path(__file__).resolve().parent.parent / "driver/tests/fixtures/unit"
SESSIONS = {
    "seconds": 1.6,
    "question": "Does the code free the files when a session crashes?",
    "red-team": ["two_sessions_hold_one_file", "by"],
    "reviewer": [["statements: nothing says who holds a file after its session ends"], []],
    "implementer": ["ask", "work"],
}
STEPS = ["spec", "statements", "attack", "kill", "code"]
POSITIONS = ["spec-writer", "statement-writer", "red-team", "kill-writer", "implementer", "reviewer"]


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def project(repo, notes):
    write(notes / "do.json", json.dumps(SESSIONS))
    command = json.dumps([sys.executable, str(FIXTURES / "stand_in.py"), str(notes)])
    write(repo / "pdd.toml", f'[humans.owner]\ntime_zone = "UTC"\n[worker]\ncommand = {command}\ntimeout_seconds = 60\n')
    for step in STEPS:
        write(repo / f".pdd/gates/unit-{step}.toml", f'name = "unit-{step}"\nkinds = ["unit-{step}"]\nwhen = "every-commit"\n'
              f'cost_rank = 1\ncommand = ["sh", "{{base}}/gate.sh", "{step}"]\ninputs = []\nnegative_controls = ["refused"]\n')
        write(repo / f".pdd/controls/unit-{step}/refused/IS_CONTROL", "x\n")
    shutil.copy(FIXTURES / "gate.sh", repo / "gate.sh")
    for agent in POSITIONS:
        write(repo / f".claude/agents/{agent}.md", f"You are the {agent}.\n")
    write(repo / ".gitignore", "plan/*\n!plan/operations/\n!plan/units/\n.pdd/work/\n")
    write(repo / "core/src/lib.rs", "pub mod holders;\n")
    write(repo / "requirements.md", "One session at a time may hold a file.\n")
    write(repo / "plan/units/holders.toml", 'id = "holders"\npurpose = "Who holds a file."\nrequirements = ["requirements.md"]\n'
          'directory = "core/src/holders"\nfunctions = ["holder"]\n')
    git = ["git", "-c", "user.name=recording", "-c", "user.email=recording@invalid", "-c", "init.defaultBranch=main"]
    for args in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "start"]):
        subprocess.run([*git, *args], cwd=repo, check=True)


def main():
    pdd, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    with tempfile.TemporaryDirectory(prefix="pdd-recording-") as tmp:
        repo = Path(tmp) / "shop"
        project(repo, Path(tmp) / "notes")
        begin = time.monotonic()
        now = lambda: round(time.monotonic() - begin, 2)
        states, typed, last = [], [], {}

        def look():
            for file in (repo / "plan/ops").glob("*.json"):
                record = json.loads(file.read_text())
                if last.get(file.name) != record["state"]:
                    last[file.name] = record["state"]
                    what = {k: record[k] for k in ("position", "state", "survivors", "accepted", "failure_log", "phase") if k in record}
                    what["findings"] = [f["text"] for f in record["findings"]]
                    states.append({"at": now(), "step": record["operation"].removeprefix("holders.")} | what)

        def run():
            typed.append({"at": now(), "command": "pdd run"})
            with open(Path(tmp) / "printed", "w+") as printed:
                process = subprocess.Popen([pdd, "run"], cwd=repo, stdout=printed, stderr=subprocess.STDOUT)
                running = True
                while running:
                    # Look at the files once more after the end, for the last states.
                    running = process.poll() is None
                    if now() > 90:
                        process.kill()
                        sys.exit("the run did not end in 90 seconds")
                    look()
                    time.sleep(0.03)
                printed.seek(0)
                typed[-1] |= {"ended": now(), "output": printed.read(), "exit": process.returncode}

        run()
        time.sleep(4)
        questions = [json.loads(line) for line in (repo / "plan/pending.jsonl").read_text().splitlines()]
        asks = [s for s in states if s["state"] == "Blocked"][-1]
        text = f'operation = "holders.{asks["step"]}"\nblock = {asks["phase"]}\ntext = "Yes, free them at once."\n'
        write(Path(tmp) / "answer.toml", text)
        at = now()
        said = subprocess.run([pdd, "answer", Path(tmp) / "answer.toml"], cwd=repo, capture_output=True, text=True)
        typed.append({"at": at, "command": "pdd answer answer.toml", "output": said.stdout + said.stderr, "answer": text})
        time.sleep(3)
        run()
        time.sleep(4)
        text = json.loads(typed[-1]["output"])["units"][0]["approval"]["text"]

        def type_(command, *program):
            at = now()
            said = subprocess.run(program, cwd=repo, capture_output=True, text=True, check=True)
            typed.append({"at": at, "command": command, "output": said.stdout if program[0] == pdd else ""})
            time.sleep(2.5)

        merge = ["git", "-c", "user.name=recording", "-c", "user.email=recording@invalid", "merge", "-q", "--no-ff", "-m", "merge"]
        type_("git merge pdd/statements/holders", *merge, "pdd/statements/holders")
        merged = subprocess.run(["git", "ls-files", "core/", "statements/", "mutants/"], cwd=repo, capture_output=True, text=True)
        type_(f"pdd decide holders --text {text} approve", pdd, "decide", "holders", "--text", str(text), "approve")
        run()
        git = lambda *args: subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True, check=True).stdout.split()
        branch = git("ls-tree", "-r", "--name-only", "pdd/unit/holders", "core/", "statements/", "mutants/")
        base = git("ls-tree", "-r", "--name-only", "HEAD", "core/", "statements/", "mutants/")
        clean = lambda t: re.sub(r"[0-9a-f]{40}", lambda m: m[0][:7], t.replace(tmp, "~"))
        for t in typed:
            t["output"] = clean(t["output"])
        version = subprocess.run([pdd, "--version"], capture_output=True, text=True).stdout.strip()
    record = {"version": version, "states": states, "typed": typed, "questions": questions, "branch": branch, "base": base,
              "merged": merged.stdout.split()}
    out.write_text(json.dumps(record, indent=1) + "\n")
    print(f"wrote {out}: {len(states)} changes of state in {typed[-1]['ended']} seconds")


if __name__ == "__main__":
    main()
