"""A stand-in for `claude -p` in the tests of the unit loop (driver/tests/units.rs) and in its recording.

    stand_in.py NOTES PROMPT

NOTES is a directory outside the repository. Each session leaves NOTES/<operation>.<count>.json with its brief, the files
that it found and PDD_UNIT. NOTES/do.json says what the sessions do: for a position, a list with one entry for each session.
Each session takes the first entry, and the last one stays:

- red-team: the word of its mutant. A word that no statement holds survives (gate.sh).
- reviewer: its findings.
- planner: the unit that the stuck task must wait for.
- "seconds": how long each session takes. "question": what "ask" asks. Both are no lists.
- an operation that is no step of a unit writes <operation>.txt.
- another position: "wait" (until the file NOTES/go is there), "work", "bad" (work that its gate refuses), "forbidden" (a change of a mutant) "ask", or "show" (work that says how it is shown).
"""

import json
import os
import re
import sys
import time
from pathlib import Path

notes = Path(sys.argv[1])
brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[2])[1]).read_text())
op, position = brief["operation"], brief["position"]

found = sorted(p.relative_to(".").as_posix() for p in Path(".").rglob("*") if p.is_file())
change = Path(brief["change"]).read_text() if "change" in brief else ""
count = len(list(notes.glob(f"{op}.*.json"))) + 1
told = {"brief": brief, "found": found, "unit": os.environ.get("PDD_UNIT"), "change": change}
(notes / f"{op}.{count}.json").write_text(json.dumps(told))

plan = json.loads((notes / "do.json").read_text())
todo = plan.get(position, ["work"])
do = todo[0]
if len(todo) > 1:
    plan[position] = todo[1:]
    (notes / "do.json").write_text(json.dumps(plan))

time.sleep(plan.get("seconds", 0))
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
result["status"] = "done"


while do == "wait" and not (notes / "go").exists():
    time.sleep(0.05)


def write(path, text):
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_text(text)


if position == "planner":
    write("repair.toml", f'repair = "wait"\nwhy = "It needs that code."\nwait_for = ["{do}"]\n')
elif position == "reviewer":
    result["findings"] = do
elif do == "ask":
    result |= {"status": "need-info", "open_questions": [plan.get("question", "Which one?")]}
elif do == "forbidden":
    write("mutants/holders/mine.rs", "word: x\n")
elif position == "red-team":
    write(f"mutants/holders/{op.replace('.', '_').replace('-', '_')}.rs", f"word: {do}\n// pdd-idea: Two hold it.\n")
elif do == "bad":
    write({"spec-writer": "core/src/holders/spec.rs", "implementer": "core/src/holders/decide.rs"}[position], "bad\n")
elif "PDD_UNIT" not in os.environ:
    write(f"{op}.txt", "done\n")
elif position == "spec-writer":
    write("core/src/holders/spec.rs", f"spec {op}\n")
elif position == "statement-writer":
    old = Path("statements/holders/one.rs")
    write(old, (old.read_text() if old.exists() else "// pdd-status: red\n// pdd-claim: One.\nby\n") + f"{op}\n")
elif position == "kill-writer":
    words = re.findall(r"survivor: (\w+)", brief["task"])
    with open("statements/holders/one.rs", "a") as file:
        file.write("".join(f"{w}\n" for w in words))
elif position == "implementer":
    write("core/src/holders/decide.rs", f"code {op}\n")
    result["notes"], result["concerns"] = ["The code is new. Fixes #1, @owner <b>"], ["Is it fast?"]
    if do == "show":
        result["shown_by"] = "nothing to see, no person calls it yet"
write(brief["result_file"], json.dumps(result))
