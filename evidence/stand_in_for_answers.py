"""A stand-in for `claude -p` in the recording of an answer from a decision (evidence/make_answer_video.mjs).

Each task asks one question until its brief has an answer. The planner quotes the decision for `search-page`, and makes up words for
`gift-cards`.
"""

import json
import re
import sys
from pathlib import Path

brief = json.loads(Path(re.match(r"Read (.*) and do exactly", sys.argv[1])[1]).read_text())
task = brief["operation"]
result = {k: [] for k in ("outputs", "events", "notes", "concerns", "deviations", "findings", "open_questions")}
result["status"] = "done"
QUESTIONS = {"search-page": "Does the search page show prices with tax?", "gift-cards": "Does a gift card have tax?"}
QUOTES = {"search-page": "Every page shows prices with tax.", "gift-cards": "A gift card never has tax."}
if brief["position"] == "planner":
    Path("repair.toml").write_text(
        f'repair = "answer"\nwhy = "You decided this for every page."\nfile = "decisions/0001-prices.md"\nquote = "{QUOTES[task]}"\n')
elif brief["position"] == "implementer":
    if brief.get("answer"):
        Path(brief["outputs"][0]).write_text("prices with tax\n")
        result["notes"] = ["The search page shows prices with tax."]
    else:
        result |= {"status": "need-info", "open_questions": [QUESTIONS[task]]}
Path(brief["result_file"]).parent.mkdir(parents=True, exist_ok=True)
Path(brief["result_file"]).write_text(json.dumps(result))
