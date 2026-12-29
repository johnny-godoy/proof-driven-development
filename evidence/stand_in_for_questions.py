"""A stand-in for `claude -p` in the recording of `pdd questions` (evidence/make_questions_video.mjs).

One task has a question until its brief has an answer, one reviewer has a finding until the owner decided it, and every other
session does its work.
"""

import json
import re
import sys
from pathlib import Path

brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[1])[1]).read_text())
task = brief["operation"]
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
result["status"] = "done"
if brief["position"] == "reviewer":
    if task == "rename-a-file" and "Decision:" not in json.dumps(brief):
        result["findings"] = ["The new name may start with a dot, and then the file list does not show it."]
elif task == "free-the-files" and not brief.get("answer"):
    result |= {"status": "need-info", "open_questions": ["A session crashes while it holds a file. Is the file free at once, or only after you say so?"]}
else:
    Path(brief["outputs"][0]).write_text(f"{task}\n")
Path(brief["result_file"]).parent.mkdir(parents=True, exist_ok=True)
Path(brief["result_file"]).write_text(json.dumps(result))
