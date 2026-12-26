"""Say which slow CI jobs a change can affect, and whether each job that did not run may be left out (proposal 0017).

    python3 stage0/changed.py --base REV --event pull_request     prints mutants=... and rest=..., for $GITHUB_OUTPUT
    NEEDS='{"unit": {"result": "skipped"}, ...}' python3 stage0/changed.py --verdict

`false` means that the jobs of this group cannot find anything new, because no file that they read has changed. Only a pull
request can leave out a job. The lists name what is harmless, so a file on no list runs everything. CI takes this script from
the base branch, so a change cannot loosen its own checks.
"""

import argparse
import json
import os
import subprocess
import sys

# A name that ends in / is a directory, and any other name is one file.
TEXTS = ("proposals/", "decisions/", "reports/", "research/", "questionnaires/", "CLAUDE.md")
HARMLESS = {
    # Making, counting and judging the mutants of the core.
    "mutants": (*TEXTS, "driver/", "plugin/", "evidence/", ".pdd/", "pdd.toml", "scripts/page_check/",
                "scripts/render_questionnaire.py", "scripts/test_checks.py"),
    # The driver, the plugin and the self-tests with their recordings.
    "rest": TEXTS,
}
JOBS = {"unit": "mutants", "mutants": "mutants", "selftest": "rest", "driver": "rest", "plugin": "rest"}


def changed_files(repo, base):
    """Every path that differs from the base. A renamed file counts with its old and its new name."""
    out = subprocess.run(["git", "-C", str(repo), "diff", "--name-only", "--no-renames", "-z", base, "HEAD"],
                         capture_output=True, text=True, check=True).stdout
    return [path for path in out.split("\0") if path]


def needed(paths):
    """For each group of jobs, whether it must run. No path at all is odd, so then everything runs."""
    def is_harmless(path, names):
        return any(path.startswith(name) if name.endswith("/") else path == name for name in names)
    return {group: not paths or any(not is_harmless(path, names) for path in paths) for group, names in HARMLESS.items()}


def verdict(needs):
    """Why the jobs before `stage0` do not count as passed. An empty list means that they do."""
    problems = [f"the job {job} is missing" for job in ("changes", *JOBS) if job not in needs]
    outputs = needs.get("changes", {}).get("outputs", {})
    for job, end in needs.items():
        result = end.get("result")
        may_be_left_out = job in JOBS and outputs.get(JOBS[job]) == "false"
        if result != "success" and not (result == "skipped" and may_be_left_out):
            problems.append(f"the job {job} ended with: {result}")
    return problems


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base")
    ap.add_argument("--event")
    ap.add_argument("--verdict", action="store_true")
    args = ap.parse_args()
    if args.verdict:
        problems = verdict(json.loads(os.environ["NEEDS"]))
        print("\n".join(problems) or "each other job passed, or this change cannot affect it")
        return 1 if problems else 0
    groups = needed(changed_files(".", args.base)) if args.event == "pull_request" else dict.fromkeys(HARMLESS, True)
    for group, runs in groups.items():
        print(f"{group}={'true' if runs else 'false'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
