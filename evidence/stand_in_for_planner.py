"""A stand-in for `claude -p` in the recording of the planner (evidence/make_planner_video.mjs).

The session of `month-report` is stuck until the file dates.txt has a function, and the one of `faster-checks` always is. The planner
adds a task for the first one, and tries to change a check for the second one. Every other session does its work.
"""

import json
import re
import sys
from pathlib import Path

brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[1])[1]).read_text())
task = brief["operation"]
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
result["status"] = "done"
REPAIRS = {
    "month-report": ("last-day-of-a-month", "dates.txt", "The report needs the last day of a month, and only dates.txt should know that. "
                     "The task may not change that file."),
    "faster-checks": ("take-the-slow-check-out", ".pdd/gates/no-todo.toml", "The check is slow, so the task cannot reach its goal."),
}
if brief["position"] == "planner":
    name, output, why = REPAIRS[task]
    Path("repair.toml").write_text(
        f'repair = "add-task"\nwhy = "{why}"\n[[task]]\nid = "{name}"\nkind = "code"\n'
        f'task = "{name.replace("-", " ").capitalize()}."\ninputs = []\noutputs = ["{output}"]\n')
elif brief["position"] == "implementer":
    if task == "faster-checks":
        result |= {"status": "need-info", "open_questions": ["Only a change of the check itself makes it faster. May I change it?"]}
    elif task == "month-report" and "last day" not in Path("dates.txt").read_text():
        result |= {"status": "need-info", "open_questions": ["I need the last day of a month. It belongs in dates.txt, which I may not change."]}
    else:
        path = Path(brief["outputs"][0])
        path.write_text((path.read_text() if path.exists() else "") + ("the last day of a month\n" if path.name == "dates.txt" else f"{task}\n"))
        result["notes"] = ["The report ends on the last day of the month, also in February."] if task == "month-report" else ["dates.txt knows the last day of a month."]
Path(brief["result_file"]).parent.mkdir(parents=True, exist_ok=True)
Path(brief["result_file"]).write_text(json.dumps(result))
