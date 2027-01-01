#!/usr/bin/env python3
"""Let the driver build a finished unit of this repository again, with the real gates and a stand-in for `claude`.

    cargo build --locked -p pdd-driver
    VERUS=... python3 scripts/replay_unit.py target/debug/pdd scripts/replay_ready.toml [--leave-out STATEMENT]

It takes the files of the unit out of a copy of the repository, commits the unit file there, and types `pdd run`. Then it
merges the statements, approves them and runs pdd again, for the last check of the whole branch. Each session is this
script again (`--session`): it hands in the finished files that its position writes, after it ran the check that its task
names. With --leave-out, the statement writer leaves one statement out, so that a round has survivors, and the kill writer
hands it in. It prints how each step ended, and fails when the unit does not get to its end or when a file of the branch
differs from the finished one.

It takes as long as the gates of the unit do: 46 minutes for `ready` on 4 cores. It shows that the driver and the gates
fit together. It does not show that a real session does the work well.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GIT = ["git", "-c", "user.name=replay", "-c", "user.email=replay@invalid"]
SLOW = "unit-kill"


def write_result(brief, findings=()):
    result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
    Path(brief["result_file"]).write_text(json.dumps(result | {"status": "done", "findings": list(findings)}))


def stop(done, why):
    # The driver does not show what a session prints.
    with open(done.parent / "problems.txt", "a") as file:
        file.write(why + "\n")
    sys.exit(why)


def lib_of(own):
    """The file that declares the unit."""
    return f"{Path(own).parent.as_posix()}/lib.rs"


def session(done, left_out, prompt):
    """One session, in its own folder. `done` holds the finished files."""
    done = Path(done)
    brief = json.loads(Path(re.match(r"Read (.*) and do exactly", prompt)[1]).read_text())
    unit = tomllib.loads(Path(f"plan/units/{brief['unit']}.toml").read_text())
    own, name = unit["directory"], Path(unit["directory"]).name
    files = [p.relative_to(done).as_posix() for p in done.rglob("*") if p.is_file()]
    code = [f for f in files if f.startswith(own + "/") and Path(f).stem not in ("spec", "complete", "mod", "candidates")]
    writes = {
        "spec-writer": [f"{own}/spec.rs", lib_of(own)],
        "statement-writer": [f for f in files if f.startswith(f"statements/{name}/") and Path(f).stem != left_out],
        "red-team": [f for f in files if f.startswith(f"mutants/{name}/")],
        "kill-writer": [f for f in files if f.startswith(f"statements/{name}/")
                        or f.endswith(("complete.rs", "candidates.toml"))],
        "implementer": code,
        "reviewer": [],
    }[brief["position"]]
    if brief["position"] == "red-team":
        # The first round tries all but one, so that the second round has a new one.
        first = ".3-" in brief["operation"]
        writes = writes[1:] if first else writes[:1]
    for f in writes:
        Path(f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(done / f, f)
    check = re.search(r"Before you end, run in your folder: `([^`]*)`", brief["task"])
    if check and brief["kind"] != SLOW:
        ran = subprocess.run(check[1].split(), capture_output=True, text=True)
        if ran.returncode != 0:
            stop(done, f"the check of the task of {brief['operation']} fails in its folder:\n{ran.stdout}{ran.stderr}")
    if brief["position"] != "reviewer" and not check:
        stop(done, f"the task of {brief['operation']} names no check")
    write_result(brief)


def main(pdd, unit_file, left_out):
    pdd, text = Path(pdd).resolve(), Path(unit_file).read_text()
    unit = tomllib.loads(text)
    own, name = unit["directory"], Path(unit["directory"]).name
    with tempfile.TemporaryDirectory(prefix="pdd-replay-") as tmp:
        repo, done = Path(tmp) / "repo", Path(tmp) / "done"
        repo.mkdir()
        names = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT,
                               capture_output=True, text=True, check=True).stdout.split("\0")
        for f in filter(None, names):
            if (ROOT / f).is_file():
                (repo / f).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(ROOT / f, repo / f)
        for d in (own, f"statements/{name}", f"mutants/{name}"):
            if (repo / d).exists():
                shutil.copytree(repo / d, done / d)
                shutil.rmtree(repo / d)
        lib = repo / lib_of(own)
        shutil.copy(lib, done / lib_of(own))
        lib.write_text(lib.read_text().replace(f"pub mod {name};\n", ""))
        # The driver writes the list of statements for each folder and each commit. The first commit needs one without them.
        sys.path.insert(0, str(repo / "scripts"))
        import check_statements
        check_statements.wire(repo)
        shutil.rmtree(repo / "plan", ignore_errors=True)
        (repo / "plan/units").mkdir(parents=True)
        (repo / f"plan/units/{unit['id']}.toml").write_text(text)
        me = [sys.executable, str(Path(__file__).resolve()), "--session", str(done), left_out or "-"]
        config = (repo / "pdd.toml").read_text()
        config = re.sub(r"command = \[.*?\n\]", lambda _: "command = " + json.dumps(me), config, flags=re.S)
        (repo / "pdd.toml").write_text(config)
        for args in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "without the unit"]):
            subprocess.run([*GIT, *args], cwd=repo, check=True)

        def run():
            ran = subprocess.run([pdd, "run", unit["id"]], cwd=repo, capture_output=True, text=True, env=os.environ)
            print(ran.stdout + ran.stderr, flush=True)
            return json.loads(ran.stdout)["units"][0]

        end = run()
        if end["end"] == "waits for your approval":
            approval = end["approval"]
            subprocess.run([*GIT, "merge", "-q", "--no-ff", "-m", "merge", approval["branch"]], cwd=repo, check=True)
            subprocess.run([pdd, "decide", unit["id"], "--text", str(approval["text"]), "approve"], cwd=repo, check=True)
            end = run()
        log = (repo / "plan/events.jsonl").read_text().splitlines()
        problems = Path(tmp) / "problems.txt"
        print(problems.read_text()[-3000:] if problems.exists() else "no session had a problem")
        for record in sorted((repo / "plan/ops").glob("*.json")):
            r = json.loads(record.read_text())
            print(f"{r['operation']}: {r['state']}", (r["survivors"] or r["failure_log"] or "")[:600], sep="\n  ")
        differs = []
        for path in filter(Path.is_file, done.rglob("*")):
            file = path.relative_to(done).as_posix()
            blob = ["git", "cat-file", "blob", f"pdd/unit/{unit['id']}:{file}"]
            # The driver writes mod.rs in its own form.
            if path.name != "mod.rs" and subprocess.run(blob, cwd=repo, capture_output=True).stdout != path.read_bytes():
                differs.append(file)
        print(f"{len(log)} entries in the log; files that differ from the finished unit: {differs or 'none'}")
        if end["end"] != "done" or differs:
            sys.exit(1)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--session"]:
        session(*sys.argv[2:])
    else:
        args = sys.argv[1:]
        leave = args.pop(args.index("--leave-out") + 1) if "--leave-out" in args else None
        args = [a for a in args if a != "--leave-out"]
        if len(args) != 2:
            sys.exit(__doc__)
        main(*args, leave)
