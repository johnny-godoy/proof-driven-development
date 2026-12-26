"""Record which work the driver starts first when a unit and a short task may both start, with one session at a time.

    cargo build --locked -p pdd-driver
    python3 evidence/record_ask_early.py target/debug/pdd /tmp/early.json

The project is the one of record_unit_loop_run.py with one more task. The sessions are a stand-in, and everything in the output
comes from the files and the output of the driver. `evidence/make_ask_early_video.mjs` turns it into a video.
"""

import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import record_unit_loop_run as unit_loop

TASK = "write-the-help"


def main():
    pdd, out = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
    unit_loop.SESSIONS.clear()
    unit_loop.SESSIONS.update({"seconds": 1.6, "red-team": ["by"], "reviewer": [[]]})
    with tempfile.TemporaryDirectory(prefix="pdd-recording-") as tmp:
        repo = Path(tmp) / "shop"
        unit_loop.project(repo, Path(tmp) / "notes")
        with open(repo / "pdd.toml", "a") as file:
            file.write("[pool]\nsessions = 1\n")
        unit_loop.write(repo / f"plan/operations/{TASK}.toml", f'id = "{TASK}"\nkind = "code"\nposition = "implementer"\n'
                        f'task = "Write the help."\ninputs = []\noutputs = ["{TASK}.txt"]\nafter = []\n')
        unit_loop.write(repo / ".pdd/gates/help.toml", 'name = "help"\nkinds = ["code"]\nwhen = "every-commit"\ncost_rank = 1\n'
                        f'command = ["test", "-f", "{TASK}.txt"]\ninputs = []\nnegative_controls = ["no-help"]\n')
        unit_loop.write(repo / ".pdd/controls/help/no-help/IS_CONTROL", "x\n")
        git = ["git", "-c", "user.name=recording", "-c", "user.email=recording@invalid"]
        for args in (["add", "-A"], ["commit", "-qm", "a short task"]):
            subprocess.run([*git, *args], cwd=repo, check=True)
        begin = time.monotonic()
        states, last = [], {}
        with open(Path(tmp) / "printed", "w+") as printed:
            process = subprocess.Popen([pdd, "run"], cwd=repo, stdout=printed, stderr=subprocess.STDOUT)
            running = True
            while running:
                # Look once more after the end, for the last states.
                running = process.poll() is None
                now = round(time.monotonic() - begin, 2)
                if now > 60:
                    process.kill()
                    sys.exit("the run did not end in 60 seconds")
                for file in (repo / "plan/ops").glob("*.json"):
                    record = json.loads(file.read_text())
                    if last.get(file.name) != record["state"]:
                        last[file.name] = record["state"]
                        states.append({"at": now, "name": record["operation"], "state": record["state"]})
                time.sleep(0.03)
            printed.seek(0)
            output = json.loads(printed.read())
        version = subprocess.run([pdd, "--version"], capture_output=True, text=True).stdout.strip()
    out.write_text(json.dumps({"version": version, "task": TASK, "end": now, "states": states, "output": output}, indent=1) + "\n")
    print(f"wrote {out}: {len(states)} changes of state in {now} seconds")


if __name__ == "__main__":
    main()
