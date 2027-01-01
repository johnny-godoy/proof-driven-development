"""A stand-in for `claude -p` in the recording of a task that waits for another one (evidence/make_wait_video.mjs).

The task `search-page` asks for help until `tax.txt` is in its folder. The planner lets it wait for the task that makes this file.
"""

import json
import re
import sys
from pathlib import Path

brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[1])[1]).read_text())
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
result["status"] = "done"
if brief["position"] == "planner":
    Path("repair.toml").write_text(
        'repair = "wait"\nwhy = "The page reads tax.txt, and the task tax-table makes that file."\nwait_for = ["tax-table"]\n')
elif brief["position"] == "implementer":
    if brief["operation"] == "search-page" and not Path("tax.txt").exists():
        result |= {"status": "need-info", "open_questions": ["The file tax.txt is not there. What is the tax of a book?"]}
    else:
        Path(brief["outputs"][0]).write_text("a line\n")
        result["notes"] = ["The file is written."]
Path(brief["result_file"]).parent.mkdir(parents=True, exist_ok=True)
Path(brief["result_file"]).write_text(json.dumps(result))
