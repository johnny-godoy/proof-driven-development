"""Run the real stage0/ci_progress.py while a stand-in for GitHub replays a real run of our CI, and print each text of its comment.

    python3 evidence/record_ci_progress.py > texts.json

ci_run_that_failed.json has the jobs of that run, with their times and their first errors. A minute passes at once here. The output is
[{"minute": 6, "text": "..."}, ...]. It fails when the script writes more than one comment, or shows an error too late.
"""

import json
import sys
from datetime import datetime
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "stage0"))
import ci_progress  # noqa: E402

JOBS = json.loads((HERE / "ci_run_that_failed.json").read_text())
START = min(datetime.fromisoformat(job["created"]) for job in JOBS)
now, texts = [0], []


def seconds(time):
    return (datetime.fromisoformat(time) - START).total_seconds()


def as_github_says(number, job):
    status = "completed" if seconds(job["ended"]) <= now[0] else "in_progress" if seconds(job["started"]) <= now[0] else "queued"
    done = status == "completed"
    steps = [{"name": job["failed_step"], "conclusion": "failure"}] if done and "log" in job else []
    return {"id": number, "name": job["name"], "status": status, "conclusion": job["conclusion"] if done else None, "steps": steps,
            "html_url": "https://github.com"}


def api(method, path, data=None, text=False):
    if "/actions/runs?" in path:
        over = all(seconds(job["ended"]) <= now[0] for job in JOBS)
        return {"workflow_runs": [{"id": 1, "event": "pull_request", "name": "stage0", "workflow_id": 1, "run_number": 1, "path": "stage0.yml",
                                   "status": "completed" if over else "in_progress"}]}
    if path.endswith("/logs"):
        return "\n".join(JOBS[int(path.split("/")[-2])]["log"])
    if "/jobs?" in path:
        return {"jobs": [as_github_says(n, job) for n, job in enumerate(JOBS) if seconds(job["created"]) <= now[0]]}
    if path.endswith("/pulls/114"):
        return {"head": {"sha": "0c4bc0a2f5"}}
    if method == "GET":
        return []
    assert (method == "POST") == (not texts), "there is one comment, and it changes"
    texts.append({"minute": round(now[0] / 60), "text": data["body"]})
    return {"id": 1}


ci_progress.api = api
env = {"GITHUB_REPOSITORY": "the/project", "NUMBER": "114", "HEAD_SHA": "0c4bc0a2f5", "GITHUB_SERVER_URL": "https://github.com", "GITHUB_WORKFLOW": "progress"}
end = ci_progress.watch(env, lambda s: now.__setitem__(0, now[0] + s), lambda: now[0])
assert end == "every other workflow ended", end
first = next(t["minute"] for t in texts if "an input is missing" in t["text"])
assert first <= min(seconds(job["ended"]) for job in JOBS if job["conclusion"] == "failure") / 60 + 2, "the error comes at most two minutes after it happened"
print(json.dumps(texts))
