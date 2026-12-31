"""Show how far CI is in one comment on the pull request, while it runs.

    python3 -I stage0/ci_progress.py

A workflow of its own runs this (progress.yml). It looks once a minute at every other workflow of the same commit. It changes its
comment at once for an error and for the end, and otherwise at most every five minutes. When a job fails, the comment shows the lines
before the first error, so nobody waits for the slow jobs or searches in a log. It ends when the others ended, or when the pull
request has a newer commit.

It has the right to write a comment. So CI takes it from the base branch, it runs nothing of the change, and it reads the names of the
jobs and their logs as data. It checks nothing: a pull request does not wait for it, and its comment is no proof that a check passed.
"""

import json
import os
import re
import subprocess
import sys
import time

MARK = "<!-- the progress of CI, written by ci_progress.py -->"
BOT = "github-actions[bot]"
# GitHub allows a repository 1000 requests of its workflows in an hour, for all pull requests together. One look needs one request, and
# one more for each other workflow. After a refusal the next look waits longer, up to SLOWEST.
EVERY, SLOWEST = 60, 900
# Each change of the comment wakes a Claude session that watches the pull request, and that costs. So only an error and the end are
# written at once, and the rest at most this often.
CALM = 300
LONGEST = 5 * 3600
# So long nobody else may be there: then this commit has no other workflow.
ALONE = 180
# How many failures show their log, and how much of it.
LOGS, LINES, WIDTH, LETTERS = 5, 30, 300, 5000
FAILED = ("failure", "timed_out", "action_required", "startup_failure")
STATES = (("failed", "❌ Failed"), ("cancelled", "🚫 Cancelled"), ("running", "🔄 Running"), ("waiting", "⏳ Waiting"),
          ("passed", "✅ Passed"), ("skipped", "➖ Did not run"))
NOISE = re.compile(r"^\ufeff?\d{4}-\d\d-\d\dT[\d:.]+Z |\x1b\[[\d;]*[A-Za-z]|##\[(?:end)?group\]")


class Refused(Exception):
    """GitHub did not do what was asked. The next look can work again."""


def api(method, path, data=None, text=False):
    command = ["gh", "api", "-X", method, path] + (["--input", "-"] if data is not None else [])
    ran = subprocess.run(command, input=json.dumps(data).encode() if data is not None else None, capture_output=True)
    if ran.returncode != 0:
        raise Refused(f"{method} {path}: {ran.stderr.decode(errors='replace').strip()}")
    said = ran.stdout.decode(errors="replace")
    return said if text else json.loads(said or "null")


def pages(path, key):
    """Every entry of a list that GitHub gives in pages."""
    found, page = [], 1
    while True:
        entries = api("GET", f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        entries = entries[key] if key else entries
        found += entries
        if len(entries) < 100:
            return found
        page += 1


# ---- what the comment says ----

def plain(text):
    """A name, which must not become a link, a tag or a message to a person."""
    text = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("@", "@\u200b")
    return re.sub(r"([\\`*_\[\]()#!|~])", r"\\\1", " ".join(text.split()))


def block(text):
    longest = max((len(m) for m in re.findall(r"`+", text)), default=0)
    fence = "`" * max(3, longest + 1)
    return f"{fence}text\n{text}\n{fence}"


def state_of(job):
    if job["status"] != "completed":
        return "running" if job["status"] == "in_progress" else "waiting"
    if job["conclusion"] in FAILED:
        return "failed"
    return {"success": "passed", "cancelled": "cancelled", "stale": "cancelled"}.get(job["conclusion"], "skipped")


def counted(number):
    return f"{number} job" + ("" if number == 1 else "s")


def names(jobs):
    """The names in one line. Jobs that differ only in the number at the end stand together: mutants 1, 2, 3."""
    groups = {}
    for job in jobs:
        name, number = re.fullmatch(r"(.*?)(?: (\d+))?", " ".join(job["name"].split())).groups()
        groups.setdefault(name, []).append(number)
    return "; ".join(" ".join([plain(name), ", ".join(sorted((n for n in numbers if n), key=int))]).strip() for name, numbers in groups.items())


def first_error(log):
    """The lines before the first error of a job. A tool prints there what is wrong."""
    lines = [NOISE.sub("", line).rstrip()[:WIDTH] for line in log.splitlines()]
    at = next((n for n, line in enumerate(lines) if line.startswith("##[error]")), len(lines))
    kept = [line for line in lines[max(0, at + 1 - LINES):at + 1] if line]
    return "\n".join(kept)[-LETTERS:]


def comment(jobs, logs, over, sha, page):
    """The text of the comment. `logs` has the lines before the error of a failed job, by its id."""
    by_state = {state: [job for job in jobs if state_of(job) == state] for state, _ in STATES}
    failed, count = by_state["failed"], len(jobs)
    open_ones = len(by_state["running"]) + len(by_state["waiting"])
    if not over:
        title = f"⏳ CI is running: {count - open_ones} of {counted(count)} finished" + (f", {len(failed)} failed" if failed else "")
    elif failed:
        title = f"❌ CI failed: {len(failed)} of {counted(count)}"
    elif by_state["cancelled"] or open_ones or not count:
        title = "🚫 CI did not finish"
    else:
        title = f"✅ CI passed: {counted(len(by_state['passed']))}"
    parts = [MARK, f"## {title}"]
    rows = [f"| {word} | {len(by_state[state])} | {names(by_state[state])} |" for state, word in STATES if by_state[state]]
    if rows:
        parts.append("\n".join(["| State | Jobs | Which |", "| --- | --- | --- |", *rows]))
    for n, job in enumerate(failed):
        step = next((s["name"] for s in job.get("steps") or [] if s.get("conclusion") in FAILED), None)
        parts.append(f"### ❌ {plain(job['name'])}" + (f": {plain(step)}" if step else ""))
        if n < LOGS and logs.get(job["id"]):
            parts.append(block(logs[job["id"]]))
        parts.append(f"[The whole log]({job['html_url']})")
    if not over:
        parts.append("This comment changes by itself. Some jobs start only when others are finished, so the number of jobs can grow.")
    parts.append(f"Commit {sha[:10]}. [All checks]({page}).")
    return "\n\n".join(parts) + "\n"


# ---- what GitHub knows ----

def newest_runs(runs, own):
    """The newest run of each other workflow that this pull request started."""
    newest = {}
    for run in runs:
        if run["event"] == "pull_request" and run["name"] != own:
            old = newest.get(run["workflow_id"])
            if old is None or run["run_number"] > old["run_number"]:
                newest[run["workflow_id"]] = run
    return sorted(newest.values(), key=lambda run: run["path"])


def look(repo, sha, own):
    """(the jobs of the other workflows, whether all of them ended)."""
    runs = newest_runs(pages(f"{repo}/actions/runs?head_sha={sha}", "workflow_runs"), own)
    jobs = []
    for run in runs:
        of_run = pages(f"{repo}/actions/runs/{run['id']}/jobs?filter=latest", "jobs")
        # A run with a wrong workflow file fails and has no job.
        jobs += of_run or ([{**run, "steps": []}] if run["status"] == "completed" else [])
    return jobs, bool(runs) and all(run["status"] == "completed" for run in runs)


def read_logs(repo, jobs, logs):
    """Add the lines before the error of each job that failed since the last look."""
    for job in [job for job in jobs if state_of(job) == "failed"][:LOGS]:
        if job["id"] not in logs:
            try:
                logs[job["id"]] = first_error(api("GET", f"{repo}/actions/jobs/{job['id']}/logs", text=True))
            except Refused as why:  # GitHub has the log a moment after the end of the job
                print(why, flush=True)


def write(repo, number, text, known):
    """Change our comment, or make it. Returns its id."""
    if known is None:
        known = next((c["id"] for c in pages(f"{repo}/issues/{number}/comments", None)
                      if c["user"]["login"] == BOT and c["body"].startswith(MARK)), None)
    if known is None:
        return api("POST", f"{repo}/issues/{number}/comments", {"body": text})["id"]
    api("PATCH", f"{repo}/issues/comments/{known}", {"body": text})
    return known


def watch(env, sleep=time.sleep, clock=time.monotonic):
    name, number, sha = env["GITHUB_REPOSITORY"], int(env["NUMBER"]), env["HEAD_SHA"]
    repo, page = f"repos/{name}", f"{env['GITHUB_SERVER_URL']}/{name}/pull/{number}/checks"
    start, posted, known, logs, wait, news, written = clock(), None, None, {}, EVERY, None, 0
    while clock() - start < LONGEST:
        try:
            jobs, over = look(repo, sha, env["GITHUB_WORKFLOW"])
            if not jobs and clock() - start > ALONE:
                return "this commit has no other workflow"
            missing = len(logs)
            read_logs(repo, jobs, logs)
            text = comment(jobs, logs, over, sha, page)
            urgent = (over, sum(state_of(job) == "failed" for job in jobs), len(logs))
            if jobs and text != posted and (urgent != news or clock() - written >= CALM):
                if api("GET", f"{repo}/pulls/{number}")["head"]["sha"] != sha:
                    return "the pull request has a newer commit, and its own run writes the comment"
                known = write(repo, number, text, known)
                posted, news, written = text, urgent, clock()
            wait = EVERY
            wanted = min(LOGS, sum(state_of(job) == "failed" for job in jobs))
            # At the end, one more look for a log that was not there yet, as long as each look finds one.
            if over and (len(logs) >= wanted or len(logs) == missing):
                return "every other workflow ended"
        except Refused as why:
            print(why, flush=True)
            wait = min(2 * wait, SLOWEST)
        sleep(wait)
    return "the other workflows took too long"


if __name__ == "__main__":
    print(watch(os.environ))
    sys.exit(0)
