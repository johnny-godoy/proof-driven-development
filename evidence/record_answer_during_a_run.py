"""Record the driver while the owner answers a question and the run goes on.

    cargo build --locked -p pdd-driver
    python3 evidence/record_answer_during_a_run.py target/debug/pdd /tmp/answer.json

It makes a small project in a temporary directory, starts `pdd run`, waits until one operation asks, answers it with
`pdd answer`, and writes what happened, with times. Only the agent is a stand-in (stand_in_worker.sh). Everything in the
output comes from the driver: the states from its files in plan/ops/, the texts from what the commands print.
`evidence/make_video.mjs` turns the output into a video.
"""

import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

OPERATIONS = {"price-text": "price.txt", "search-page": "search.txt"}
STAND_IN = Path(__file__).resolve().parent / "stand_in_worker.sh"


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def project(repo):
    write(repo / "pdd.toml", '[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = "UTC"\n[pool]\nsessions = 2\n'
          f'[worker]\ncommand = ["sh", "{STAND_IN}"]\ntimeout_seconds = 60\n')
    write(repo / ".pdd/gates/no-todo.toml", 'name = "no-todo"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\n'
          'command = ["sh", "-c", "! grep -qx todo *.txt"]\ninputs = []\nnegative_controls = ["has-todo"]\n')
    write(repo / ".pdd/controls/no-todo/has-todo/x.txt", "todo\n")
    write(repo / "shop.txt", "a shop\n")
    for agent in ("implementer", "reviewer"):
        write(repo / f".claude/agents/{agent}.md", f"You are the {agent}.\n")
    write(repo / ".gitignore", "plan/*\n!plan/operations/\n.pdd/work/\n")
    for name, output in OPERATIONS.items():
        write(repo / f"plan/operations/{name}.toml", f'id = "{name}"\nkind = "code"\nposition = "implementer"\n'
              f'task = "Write {output}."\ninputs = []\noutputs = ["{output}"]\nafter = []\n')
    git = ["git", "-c", "user.name=recording", "-c", "user.email=recording@invalid", "-c", "init.defaultBranch=main"]
    for args in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "start"]):
        subprocess.run([*git, *args], cwd=repo, check=True)


def main():
    pdd, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    with tempfile.TemporaryDirectory(prefix="pdd-recording-") as tmp:
        repo = Path(tmp) / "shop"
        project(repo)
        answer = Path(tmp) / "answer.toml"
        begin = time.monotonic()
        now = lambda: round(time.monotonic() - begin, 2)
        states, typed = [], [{"at": 0.0, "command": "pdd run", "output": ""}]
        run = subprocess.Popen([pdd, "run"], cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        last, ask_at = {}, None
        running = True
        while running:
            # Look at the files once more after the end, for the last states.
            running = run.poll() is None
            if now() > 60:
                run.kill()
                sys.exit("the run did not end in a minute")
            for name in OPERATIONS:
                try:
                    record = json.loads((repo / f"plan/ops/{name}.json").read_text())
                except (FileNotFoundError, json.JSONDecodeError):
                    continue
                if last.get(name) != record["state"]:
                    last[name] = record["state"]
                    states.append({"at": now(), "operation": name, "state": record["state"]})
                    if record["state"] == "Blocked":
                        ask_at, block = now(), record["phase"]
            if ask_at and now() > ask_at + 4 and len(typed) == 1:
                write(answer, f'operation = "price-text"\nblock = {block}\ntext = "Yes, with tax."\n')
                typed.append({"at": now(), "command": "cat answer.toml", "output": answer.read_text()})
                said = subprocess.run([pdd, "answer", answer], cwd=repo, capture_output=True, text=True)
                typed.append({"at": now(), "command": "pdd answer answer.toml", "output": said.stdout + said.stderr})
            time.sleep(0.03)
        typed[0] |= {"ended": now(), "output": run.stdout.read(), "exit": run.returncode}
        clean = lambda t: re.sub(r"[0-9a-f]{40}", lambda m: m[0][:7], t.replace(tmp, "~"))
        for t in typed:
            t["output"] = clean(t["output"])
        version = subprocess.run([pdd, "--version"], capture_output=True, text=True).stdout.strip()
        questions = [json.loads(line) for line in (repo / "plan/pending.jsonl").read_text().splitlines()]
    out.write_text(json.dumps({"version": version, "states": states, "typed": typed, "questions": questions}, indent=1) + "\n")
    print(f"wrote {out}: {len(states)} changes of state in {typed[0]['ended']} seconds")


if __name__ == "__main__":
    main()
