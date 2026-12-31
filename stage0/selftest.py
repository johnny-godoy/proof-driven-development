"""Run every control through its gate. Stage 0 is trusted only if this passes.

A control is a directory stage0/controls/<gate>/<case>/ with:

    expect      line 1: "reject" or "accept"
                line 2 (reject only): text that a finding must contain, so
                the control fails for the intended reason and not another
    base0/      optional: an older tree, committed first
    base/       optional: the tree at the base revision
    head/       the tree under test, committed last
    message     optional: the message of that last commit

The self-test builds a fresh git repository, commits each tree in order and
runs the gate with the base revision. In every file of head/ and base/,
{BASE0} and {BASE} become the full hashes of those commits.

A negative control (reject) passes when the gate reports the expected
finding. A positive control (accept) passes when the gate reports nothing,
so a gate that rejects everything also fails the self-test.

CI judges the mutants in parts (proposal 0016). So each control of that gate
also runs in three parts, where one part alone must have the finding, and the
self-test checks that no mutant and no job is lost between the parts.

CI leaves out the jobs that a pull request cannot affect (proposal 0017). The
self-test checks which files run which jobs, and which ends of the jobs count.

A change of one unit judges that unit and the units that use it (proposal
0018). The self-test makes small cores with changes in them, and checks which
units each change judges.
"""

import contextlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import ci_progress  # noqa: E402
import evidence  # noqa: E402
from changed import JOBS, affected, changed_files, needed, tree, unit_jobs, verdict  # noqa: E402
from lib import commit_tree, part_of  # noqa: E402
from run import GATES, run_gate  # noqa: E402

CONTROLS = Path(__file__).resolve().parent / "controls"
WORKFLOW = Path(__file__).resolve().parent.parent / ".github/workflows/stage0.yml"
PARTS = [(k, 3) for k in (1, 2, 3)]


def run_case(gate, case):
    lines = (case / "expect").read_text().splitlines()
    expect, reason = lines[0].strip(), (lines[1].strip() if len(lines) > 1 else "")
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        subs, base = {}, None
        for name in ("base0", "base"):
            if (case / name).is_dir():
                sha = commit_tree(repo, case / name, subs, name)
                subs["{" + name.upper() + "}"] = sha
                base = sha if name == "base" else base
        message = case / "message"
        commit_tree(repo, case / "head", subs, message.read_text() if message.exists() else "head")
        findings = run_gate(gate, repo, base)
        parts = [run_gate(gate, repo, base, part) for part in PARTS] if gate == "mutants" else []
    if expect == "accept":
        return not findings and not any(parts), findings + sum(parts, [])
    found = [any(reason in f for f in part) for part in parts]
    return any(reason in f for f in findings) and found.count(True) == (1 if parts else 0), findings


def loses_a_mutant(split):
    """Whether `split` loses a mutant between the parts, or gives one to two parts."""
    for size in range(51):
        for n in range(1, 9):
            items = list(range(size))
            if sorted(x for k in range(1, n + 1) for x in split(items, (k, n))) != items:
                return True
    return False


def workflow_problems(text):
    """What is wrong with how the workflow joins its jobs. An empty list means nothing."""
    text = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
    jobs = dict(re.findall(r"^  ([\w-]+):\n((?:    .*\n|\n)*)", text.split("\njobs:\n")[-1] + "\n", re.M))
    mutants, last = jobs.get("mutants", ""), jobs.get("stage0", "")
    problems = []
    numbers = re.findall(r"^        part: \[([\d, ]+)\]$", mutants, re.M)
    counts = re.findall(r"--gate mutants --part \$\{\{ matrix\.part \}\}/(\d+)$", mutants, re.M)
    if len(numbers) != 1 or len(counts) != 1 or [int(k) for k in numbers[0].split(",")] != list(range(1, int(counts[0]) + 1)):
        problems.append("the job mutants does not run the parts 1 to N, each once")
    needs = re.findall(r"^    needs: \[([^\]]*)\]$", last, re.M)
    if len(needs) != 1 or {n.strip() for n in needs[0].split(",")} != set(jobs) - {"stage0", "show-evidence"}:
        problems.append("the job stage0 does not need every other job")
    if "\n    if: always()\n" not in "\n" + last or "\n        run: python3 stage0/changed.py --verdict\n" not in last:
        problems.append("the job stage0 can be skipped, and GitHub may take that for a pass")
    if re.findall(r"stage0/run\.py (.*)$", last, re.M) != ['--base "$BASE" --except mutants --except mutant-count']:
        problems.append("the job stage0 does not run every gate except the ones of the mutants")
    if ("python3 stage0/run.py --gate mutant-count \"${units[@]}\"\n" not in mutants
            or "\n          UNITS: ${{ needs.changes.outputs.units }}\n" not in mutants
            or 'for unit in $UNITS; do units+=(--unit "$unit"); done' not in mutants):
        problems.append("the job mutants does not count the mutants of the units that had to run")
    if "tar -xkf" not in mutants:
        problems.append("the job mutants could write one mutant over another")
    unit = jobs.get("unit", "")
    if ("\n        include: ${{ fromJSON(needs.changes.outputs.unit_jobs) }}\n" not in unit
            or re.findall(r'--part "([^"]*)"$', unit, re.M) != ["$PART/$PARTS"] * 2
            or re.findall(r"^        if: (.*)$", unit, re.M) != ["matrix.step == 'spec'", "matrix.step == 'code'"]):
        problems.append("the job unit does not run each part of each step")
    if ('if git show "$BASE:stage0/changed.py" > "$RUNNER_TEMP/changed.py" && '
            'grep -q "def unit_jobs" "$RUNNER_TEMP/changed.py"; then\n') not in jobs.get("changes", ""):
        problems.append("the job changes does not take the lists from the base branch")
    for job, group in JOBS.items():
        if re.findall(r"^    if: (.*)$", jobs.get(job, ""), re.M) != [f"needs.changes.outputs.{group} == 'true'"]:
            problems.append(f"the job {job} does not run exactly when the group {group} needs it")
    # The job that runs code of the change must not write, and the one that writes must not run code of the change.
    shows = jobs.get("show-evidence", "")
    writes = [name for name, body in jobs.items() if re.search(r": write(-all)?$", body, re.M)]
    if writes != ["show-evidence"] or not text.split("\njobs:\n")[0].endswith("\npermissions:\n  contents: read\n"):
        problems.append("a job that runs code of the change could write")
    if (re.findall(r"^          (?:python3|bash|node|cargo|npm).*$", shows, re.M)
            != ['          python3 -I "$RUNNER_TEMP/evidence.py" post "$RUNNER_TEMP/evidence"']
            or 'git show "$BASE:stage0/evidence.py" > "$RUNNER_TEMP/evidence.py" ||' not in shows
            or "github.event.pull_request.head.repo.full_name == github.repository" not in shows):
        problems.append("the job show-evidence could run code of the change")
    if "continue-on-error" in text:
        problems.append("a job or a step may fail without a result")
    return problems


def check_parts():
    """(name, whether it is as expected) for each check of the parts, with broken versions that each must reject."""
    yield "parts/accept-each-mutant-once", not loses_a_mutant(part_of)
    yield "parts/reject-a-lost-mutant", loses_a_mutant(lambda items, part: items[part[0]::part[1]])
    yield "parts/reject-a-mutant-in-two-parts", loses_a_mutant(lambda items, part: items[part[0] - 1:])
    for part in ((0, 3), (4, 3), (1, 0)):
        findings = run_gate("mutants", CONTROLS, None, part)
        yield f"parts/reject-part-{part[0]}-of-{part[1]}", any("there is no part" in f for f in findings)
    text = WORKFLOW.read_text()
    problems = workflow_problems(text)
    yield "workflow/accept-this-one" + "".join(f": {p}" for p in problems), not problems
    for name, old, new, reason in (
        ("a-part-is-missing", "part: [1, 2, ", "part: [1, ", "parts 1 to N"),
        ("another-number-of-parts", "matrix.part }}/6", "matrix.part }}/7", "parts 1 to N"),
        ("the-parts-are-not-needed", "plugin, template, mutants]", "plugin, template]", "need every other job"),
        ("the-last-job-can-be-skipped", "    if: always()\n", "", "can be skipped"),
        ("the-last-job-forgets-a-gate", "--except mutant-count", "--except mutant-count --except verify", "every gate except"),
        ("nobody-counts-the-mutants", '          python3 stage0/run.py --gate mutant-count "${units[@]}"\n', "", "does not count"),
        ("the-wrong-units-are-counted", "UNITS: ${{ needs.changes.outputs.units }}", "UNITS: machine", "does not count"),
        ("one-mutant-hides-another", "tar -xkf", "tar -xf", "over another"),
        ("the-units-are-a-fixed-list", "${{ fromJSON(needs.changes.outputs.unit_jobs) }}", "[{unit: machine}]", "each part of each step"),
        ("a-step-runs-only-its-first-part", '"$PART/$PARTS"', '"1/$PARTS"', "each part of each step"),
        ("a-step-never-runs", "matrix.step == 'code'", "matrix.step == 'none'", "each part of each step"),
        ("the-change-brings-its-own-lists", 'git show "$BASE:stage0', 'git show "HEAD:stage0', "from the base branch"),
        ("the-mutants-never-run", "outputs.mutants == 'true'", "outputs.mutants == 'yes'", "exactly when"),
        ("the-driver-asks-for-the-wrong-group", "outputs.rest == 'true'", "outputs.mutants == 'true'", "exactly when"),
        ("the-evidence-is-made-with-the-right-to-write", "    outputs:\n      found:", "    permissions:\n      contents: write\n    outputs:\n      found:",
         "could write"),
        ("every-job-can-write", "permissions:\n  contents: read\n", "permissions: write-all\n", "could write"),
        ("the-change-brings-the-script-that-writes", 'git show "$BASE:stage0/evidence.py"', 'git show "HEAD:stage0/evidence.py"',
         "run code of the change"),
        ("the-job-that-writes-runs-a-script-of-the-change", '          python3 -I "$RUNNER', '          bash evidence/x.sh\n          python3 -I "$RUNNER',
         "run code of the change"),
        ("nobody-waits-for-the-template", "plugin, template, mutants]", "plugin, mutants]", "need every other job"),
        ("nobody-waits-for-the-evidence", "selftest, evidence, unit", "selftest, unit", "need every other job"),
        ("a-part-may-fail", "    name: \"mutants ", "    continue-on-error: true\n    name: \"mutants ", "may fail"),
    ):
        broken = text.replace(old, new)
        yield f"workflow/reject-{name}", broken != text and any(reason in p for p in workflow_problems(broken))


def progress_problems(text, script):
    """How the workflow that writes the progress of CI could run code of the change. `script` is the line that starts it."""
    text = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
    problems = []
    if re.findall(r"^          (?!if |git |fetch|ref|persist|[A-Z_]+:)(\S.*)$", text, re.M) != [script] or text.count("run: ") != 1:
        problems.append("it runs something else than its script")
    from_base = 'git show "$BASE:stage0/ci_progress.py" > "$RUNNER_TEMP/ci_progress.py" ||' in text and "BASE: ${{ github.event.pull_request.base.sha }}" in text
    if not from_base and "\n          ref: ${{ github.event.pull_request.base.sha }}\n" not in text:
        problems.append("its script does not come from the base branch")
    if (sorted(re.findall(r"^ +([\w-]+: write(?:-all)?)$", text, re.M)) != ["pull-requests: write"] or "write-all" in text
            or "github.event.pull_request.head.repo.full_name == github.repository" not in text):
        problems.append("it has more rights than it needs")
    if re.findall(r"^on:\n((?: .*\n)+)", text, re.M) != ["  pull_request:\n"]:
        problems.append("it runs for something else than a pull request")
    return problems


def check_progress():
    """(name, whether it is as expected) for the comment with the progress of CI, and for the workflows that write it."""
    here = Path(__file__).resolve().parent.parent
    ours, theirs = 'python3 -I "$RUNNER_TEMP/ci_progress.py"', "python3 -I .pdd/tools/ci_progress.py"
    text = (here / ".github/workflows/progress.yml").read_text()
    template = (here / "template/.github/workflows/progress.yml").read_text()
    for name, one, script in (("this-one", text, ours), ("the-one-of-a-project", template, theirs)):
        problems = progress_problems(one, script)
        yield f"progress/accept-{name}" + "".join(f": {p}" for p in problems), not problems
    for name, one, script, old, new, reason in (
        ("a-script-of-the-change", text, ours, f"          {ours}", f"          bash x.sh\n          {ours}", "something else"),
        ("another-step", template, theirs, "      - name: Keep", "      - run: bash x.sh\n      - name: Keep", "something else"),
        ("the-change-brings-the-script", text, ours, 'git show "$BASE:', 'git show "HEAD:', "from the base branch"),
        ("the-project-takes-the-change", template, theirs, "base.sha }}\n          persist", "head.sha }}\n          persist", "from the base branch"),
        ("the-right-to-push", text, ours, "      contents: read", "      contents: write", "more rights"),
        ("a-fork", text, ours, "github.event.pull_request.head.repo.full_name == github.repository", "always()", "more rights"),
        ("the-event-with-all-rights", text, ours, "  pull_request:\n", "  pull_request_target:\n", "something else than a pull request"),
    ):
        broken = one.replace(old, new)
        yield f"progress/reject-{name}", broken != one and any(reason in p for p in progress_problems(broken, script))

    def job(name, status="completed", conclusion="success", number=0):
        return {"id": number or name, "name": name, "status": status, "conclusion": conclusion, "html_url": "https://log",
                "steps": [{"name": "Tests of @someone", "conclusion": conclusion}]}

    def said(jobs, over, logs=None):
        return ci_progress.comment(jobs, logs or {}, over, "0" * 40, "https://checks")

    bad, runs, waits = job("bad <b>x</b>", conclusion="failure"), job("m 2", "in_progress", None), job("m 10", "queued", None)
    text = said([job("ok"), bad, runs, waits], False, {bad["id"]: "```\nno @one"})
    yield "progress/a-run-that-goes-on", "## ⏳ CI is running: 2 of 4 jobs finished, 1 failed\n" in text and "| 🔄 Running | 1 | m 2 |" in text
    yield "progress/a-failure-shows-its-log-at-once", "````text\n```\nno @one\n````" in text
    yield "progress/names-of-the-change-stay-words", "@someone" not in text and "<b>" not in text
    yield "progress/numbers-stand-together", "| ✅ Passed | 3 | m 2, 10; n |" in said([job("m 10"), job("n"), job("m 2")], True)
    skipped = job("s", conclusion="skipped")
    for name, jobs, title in (("passed", [job("ok"), skipped], "✅ CI passed: 1 job"), ("failed", [job("ok"), bad], "❌ CI failed: 1 of 2 jobs"),
                              ("timed-out", [job("slow", conclusion="timed_out")], "❌ CI failed: 1 of 1 job"),
                              ("cancelled", [job("ok"), job("c", conclusion="cancelled")], "🚫 CI did not finish"),
                              ("unknown", [job("ok"), job("u", conclusion=None), runs], "🚫 CI did not finish")):
        yield f"progress/the-end-{name}", f"## {title}\n" in said(jobs, True)
    long = {n: "x" * 9000 for n in range(1, 60)}
    text = said([job(f"j {n}", conclusion="failure", number=n) for n in long], True, {n: ci_progress.first_error("x\n" * 9 + t) for n, t in long.items()})
    yield "progress/many-failures-fit-in-a-comment", len(text) < 65536 and text.count("### ❌") == 59
    log = "2026-12-30T05:35:45.1234567Z ##[group]Run it\n" + "2026-12-30T05:35:45.1234567Z fine\n" * 99 \
        + "2026-12-30T05:35:45.1234567Z \x1b[31mthe reason\x1b[0m\n2026-12-30T05:35:45.1234567Z ##[error]exit 1\nlater\n"
    found = ci_progress.first_error(log)
    yield "progress/the-reason-stands-before-the-error", found.endswith("fine\nthe reason\n##[error]exit 1") and found.count("\n") < ci_progress.LINES

    # A stand-in for GitHub: each look sees the next state, and the comment is there once.
    def watched(states, heads=(), other="stage0"):
        written, looks = [], []

        def api(method, path, data=None, text=False):
            if path.endswith("/pulls/7"):
                return {"head": {"sha": (list(heads) or ["head"])[min(len(looks), len(heads) or 1) - 1]}}
            if "/actions/runs?" in path:
                looks.append(path)
                if len(looks) == 2:
                    raise ci_progress.Refused("GitHub is slow")
            jobs, over = states[min(len(looks), len(states)) - 1]
            if "/actions/runs?" in path:
                run = {"id": 1, "event": "pull_request", "workflow_id": 1, "run_number": 2, "path": "a", "status": "completed" if over else "in_progress"}
                return {"workflow_runs": [run | {"name": other}, run | {"id": 9, "name": other, "run_number": 1}]}
            if "/jobs?" in path:
                return {"jobs": jobs if "/runs/1/" in path else [job("of an old run")]}
            if path.endswith("/logs"):
                return "why\n##[error]no\n"
            if method == "GET":
                return [{"id": 3, "user": {"login": "somebody"}, "body": ci_progress.MARK}]
            written.append((method, data["body"]))
            return {"id": 5}

        real, ci_progress.api = ci_progress.api, api
        now = [0]
        try:
            env = {"GITHUB_REPOSITORY": "a/b", "NUMBER": "7", "HEAD_SHA": "head", "GITHUB_SERVER_URL": "https://x", "GITHUB_WORKFLOW": "progress"}
            with contextlib.redirect_stdout(io.StringIO()):
                end = ci_progress.watch(env, lambda s: now.__setitem__(0, now[0] + s), lambda: now[0])
        finally:
            ci_progress.api = real
        return end, written

    end, written = watched([([runs], False), ([runs], False), ([runs], False), ([runs, bad], False), ([job("m 2"), bad], True)])
    yield "progress/one-comment-that-changes", [method for method, _ in written] == ["POST", "PATCH", "PATCH"]
    yield "progress/the-error-comes-before-the-end", "why" in written[1][1] and "CI is running" in written[1][1]
    yield "progress/it-ends-with-the-others", end == "every other workflow ended" and "❌ CI failed" in written[-1][1] and "old run" not in str(written)
    end, written = watched([([runs], False), *[([job(f"n {n}"), runs], False) for n in range(12)], ([job("m 2")], True)])
    yield "progress/it-does-not-write-each-minute", len(written) == 4 and "CI passed" in written[-1][1]
    end, written = watched([([runs], False), ([runs], False), ([bad], True)], ["head", "head", "newer"])
    yield "progress/a-newer-commit-ends-it", "newer commit" in end and len(written) == 1
    end, written = watched([([runs], False)], other="progress")
    yield "progress/alone-it-writes-nothing", "no other workflow" in end and not written


def check_changes():
    """(name, whether it is as expected) for what a change runs, and for which ends of the jobs count."""
    text, driver, everything = (False, False), (False, True), (True, True)
    for name, paths, expect in (
        ("a-proposal-runs-no-slow-job", ["proposals/0017-x.md", "CLAUDE.md", "BUILD_WITH_PDD.md"], text),
        ("the-driver-runs-no-mutants", ["driver/src/run.rs", "decisions/0001-x.md"], driver),
        ("a-step-of-the-plan-runs-no-mutants", ["plan/steps.toml", "proposals/0017-x.md"], driver),
        ("a-unit-of-the-plan-runs-everything", ["plan/units/x.toml"], everything),
        ("one-core-file-runs-everything", ["proposals/0017-x.md", "core/src/lib.rs"], everything),
        ("the-method-runs-everything", ["docs/method.md"], everything),
        ("a-file-of-the-method-runs-everything", ["docs/method/overview.md"], everything),
        ("a-file-on-no-list-runs-everything", ["new-kind-of-file"], everything),
        ("a-name-that-only-starts-the-same-runs-everything", ["CLAUDE.md.rs", "BUILD_WITH_PDD.md.rs"], everything),
        ("a-directory-inside-the-core-runs-everything", ["core/proposals/x.md"], everything),
        ("a-script-of-the-loop-runs-everything", ["scripts/mutate_code.py"], everything),
        ("changed-lists-run-everything", ["stage0/changed.py"], everything),
        ("a-changed-workflow-runs-everything", [".github/workflows/stage0.yml"], everything),
        ("no-changed-file-runs-everything", [], everything),
    ):
        found = needed(paths)
        yield f"changes/{name}", (found["mutants"], found["rest"]) == expect
    with tempfile.TemporaryDirectory() as tmp:
        repo, trees = Path(tmp) / "repo", Path(tmp) / "trees"
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        for tree, path in (("old", "core/src/a.rs"), ("new", "proposals/a.rs")):
            (trees / tree / path).parent.mkdir(parents=True)
            (trees / tree / path).write_text("the same text\n" * 9)
        base = commit_tree(repo, trees / "old", {}, "old")
        commit_tree(repo, trees / "new", {}, "new")
        yield "changes/a-file-that-left-the-core-runs-everything", needed(changed_files(repo, base))["mutants"]

    def ends(need_mutants, need_rest, **results):
        jobs = {job: {"result": results.get(job, "success")} for job in JOBS}
        outputs = {"mutants": need_mutants, "rest": need_rest}
        return {"changes": {"result": "success", "outputs": outputs}, **jobs}
    left_out = {"unit": "skipped", "mutants": "skipped"}
    for name, needs, passes in (
        ("accept-all-passed", ends("true", "true"), True),
        ("accept-mutants-left-out", ends("false", "true", **left_out), True),
        ("reject-mutants-skipped-by-mistake", ends("true", "true", **left_out), False),
        ("reject-skipped-without-a-reason", ends("", "", **left_out), False),
        ("reject-driver-skipped-with-the-mutants", ends("false", "true", driver="skipped"), False),
        ("reject-a-failed-job-that-could-be-left-out", ends("false", "false", unit="failure"), False),
        ("reject-a-cancelled-job", ends("false", "true", driver="cancelled"), False),
        ("reject-when-the-lists-were-not-read", {**ends("false", "false"), "changes": {"result": "failure"}}, False),
        ("reject-a-missing-job", {k: v for k, v in ends("true", "true").items() if k != "mutants"}, False),
    ):
        yield f"verdict/{name}", (not verdict(needs)) == passes


def check_evidence_of_a_stack():
    """(name, whether it is as expected) for pull requests that build on each other: main, then `one`, then `two`, then `three`."""
    import gate_shown

    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)

        def git(*args):
            return subprocess.run(["git", "-C", tmp, "-c", "user.name=x", "-c", "user.email=x@invalid", *args], check=True,
                                  capture_output=True, text=True).stdout.strip()

        def commit(script):
            git("commit", "-q", "--allow-empty", "-m", f"a change\n\nShown-By: evidence/{script}.sh")
            return git("rev-parse", "HEAD")

        git("init", "-q", "-b", "main")
        base = commit("zero")
        for name in ("one", "two", "three"):
            git("update-ref", f"refs/remotes/origin/{name}", commit(name))
        git("update-ref", "refs/remotes/origin/HEAD", base)

        def seen(head):
            git("checkout", "-q", "--detach", head)
            below = gate_shown.branches_below(repo, base)
            return sorted(below), gate_shown.lines_since(repo, base, below.values())

        yield "stack/only-what-the-change-adds", seen("origin/two") == (["one"], ["evidence/two.sh"])
        yield "stack/the-first-one-is-whole", seen("origin/one") == ([], ["evidence/one.sh"])
        # GitHub checks out a merge of the change into the base. The branch of the change is then below HEAD.
        git("checkout", "-q", "--detach", base)
        git("merge", "-q", "--no-ff", "-m", "merge", "origin/two")
        merged, before = git("rev-parse", "HEAD"), os.environ.get("GITHUB_REF")
        os.environ["GITHUB_REF"] = "refs/pull/2/merge"
        try:
            yield "stack/the-merge-of-github", seen(merged) == (["one"], ["evidence/two.sh"])
        finally:
            os.environ.pop("GITHUB_REF")
            if before is not None:
                os.environ["GITHUB_REF"] = before
        base = git("rev-parse", "origin/one")
        yield "stack/after-the-merge-of-the-first", seen("origin/two") == ([], ["evidence/two.sh"])


def check_evidence():
    """(name, whether it is as expected) for what the evidence of a change becomes."""
    with tempfile.TemporaryDirectory() as tmp:
        repo, out = Path(tmp) / "repo", Path(tmp) / "out"
        (repo / "evidence").mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        (repo / "evidence/old.jpg").write_text("old")
        (repo / "evidence/kept.jpg").write_text("kept")
        subprocess.run(["git", "-C", str(repo), "add", "evidence/kept.jpg"], check=True)
        good = "#!/bin/bash\n# Show it to @someone, <b>here</b>.\necho '```'\necho new > evidence/good.jpg\necho x > evidence/good.html\n"
        (repo / "evidence/good.sh").write_text(good)
        (repo / "evidence/bad.sh").write_text("#!/bin/bash\n# It breaks.\necho half > evidence/kept.jpg\necho half > evidence/part.png\nexit 3\n")
        with contextlib.redirect_stdout(io.StringIO()):
            yield "evidence/a-script-that-fails-fails", evidence.make(repo, ["evidence/good.sh", "evidence/bad.sh"], out) == 1
            yield "evidence/a-script-that-passes-passes", evidence.make(repo, ["evidence/good.sh"], Path(tmp) / "other") == 0
        found = evidence.checked(out)
        yield "evidence/only-what-the-script-made", [e["files"] for e in found] == [["good.jpg"], ["bad-part.png"]]
        text = evidence.comment(found, "0" * 40, "https://raw", "https://blob", "https://run")
        yield "evidence/the-pictures-are-in-the-comment", all(f"](https://raw/{f})" in text for f in ("good.jpg", "bad-part.png"))
        yield "evidence/the-comment-says-which-one-failed", text.count("This script failed") == 1 and text.index("This script failed") > text.index("### Bad")
        yield "evidence/words-of-the-change-stay-words", "@someone" not in text and "<b>" not in text and "````text" in text
        yield "evidence/a-failure-is-not-folded", "<details><summary><b>" not in text
        text = evidence.comment(found, "0" * 40, "https://raw", "https://blob", "https://run", ["claude/one"])
        yield "evidence/the-comment-names-the-branch-below", "It also contains `claude/one`" in text
        (out / "below.json").write_text(json.dumps(["claude/one", "x`<b>", 3]))
        yield "evidence/an-odd-branch-name-is-left-out", evidence.branches(out) == ["claude/one"]
        both = [found[0], found[0] | {"script": "evidence/older.sh", "about": "It shows. It fails when it breaks. Needs git."}]
        text = evidence.comment(both, "0" * 40, "https://raw", "https://blob", "https://run")
        yield "evidence/an-older-one-is-folded", "### Good" in text and "### Older" not in text and "<summary><b>Older</b></summary>\n\nIt shows.\n" in text
        three = [found[0] | {"files": ["good.gif", "good.jpg", "good.mp4"]}]
        text = evidence.comment(three, "0" * 40, "https://raw", "https://blob", "https://run")
        yield "evidence/one-link-for-each-video", text.count("![") == 2 and text.count("[Play the video](") == 1
        page = evidence.as_page(found, out)
        yield "evidence/the-page-has-the-pictures-and-the-failure", page.count("src=\"data:image/") == 2 and page.count("This script failed") == 1
        yield "evidence/words-of-the-change-are-no-html", "<b>here" not in page and "&lt;b&gt;here" in page
        long = [entry | {"printed": "x" * 6000, "words": "y" * 6000} for entry in both[:1] + both[1:] * 9]
        text = evidence.comment(long, "0" * 40, "https://raw", "https://blob", "https://run")
        yield "evidence/a-long-comment-keeps-the-pictures", len(text) < 65536 and text.count("](https://raw/good.jpg)") == 10 and "xxx" in text
        for name, entry in (("a-file-outside", {"files": ["../x.jpg"]}), ("a-page", {"files": ["good.html"]}), ("a-missing-file", {"files": ["no.jpg"]}),
                            ("another-script", {"script": "stage0/run.sh"})):
            (out / "index.json").write_text(json.dumps([found[0] | entry]))
            try:
                evidence.checked(out)
                yield f"evidence/reject-{name}", False
            except SystemExit:
                yield f"evidence/reject-{name}", True


def check_links():
    """(name, whether it is as expected) for what a link in the template means. A control directory cannot hold a link."""
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        for path in ("scripts/a.py", "docs/what-users-get.toml", "template/tools/a.py"):
            (repo / path).parent.mkdir(parents=True, exist_ok=True)
        (repo / "scripts/a.py").write_text("")
        (repo / "docs/what-users-get.toml").write_text("")
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        link = repo / "template/tools/a.py"
        for name, make, listed, reason in (
            ("accept-what-the-template-links-to", lambda: link.symlink_to("../../scripts/a.py"), "", None),
            ("reject-on-a-list-and-in-the-template", lambda: link.symlink_to("../../scripts/a.py"), '[missing]\n"scripts/a.py" = "x"\n',
             "the template has it already"),
            ("reject-a-copy-in-the-template", lambda: link.write_text(""), "", "stays in this repository only"),
        ):
            link.unlink(missing_ok=True)
            make()
            (repo / "docs/what-users-get.toml").write_text(listed)
            subprocess.run(["git", "-C", str(repo), "add", "-A"], check=True)
            with contextlib.redirect_stdout(io.StringIO()):
                found = run_gate("reaches-users", repo, None)
            yield f"reaches-users/{name}", any(reason in f for f in found) if reason else not found


def small_core():
    """A core with the units a, b (uses a), c (uses b), d (uses a statement of c) and e (uses nothing), as {path: text}."""
    files = {"core/src/lib.rs": "pub mod statements;\n", "core/src/statements.rs": "use vstd::prelude::*;\n\n", "trusted.toml": ""}
    for unit, uses in (("a", ""), ("b", "use crate::a::spec::*;\n"), ("c", "use crate::b::spec::*;\n"),
                       ("d", "fn f() { c_holds_true(); }\n"), ("e", "use crate::e::spec::*;\n")):
        files |= new_unit(files, unit, uses)
    return files


def new_unit(files, unit, uses=""):
    return {
        f"core/src/{unit}/spec.rs": f"use crate::statements::*;\n{uses}",
        f"statements/{unit}/{unit}_holds.rs": f"pub open spec fn {unit}_holds() {{}}\nproof fn {unit}_holds_true() {{}}\n",
        f"mutants/{unit}/wrong.rs": f"// a mutant of {unit}\n",
        "core/src/lib.rs": files["core/src/lib.rs"] + f"pub mod {unit};\n",
        "core/src/statements.rs": files["core/src/statements.rs"] + f'#[path = "../../statements/{unit}/{unit}_holds.rs"]\n'
                                  f"pub mod {unit}_holds;\npub use {unit}_holds::*;\n\n",
        "trusted.toml": files["trusted.toml"] + f'[[mutants]]\nunit = "{unit}"\nfile = "core/src/{unit}/x.rs"\n'
                                                'functions = ["x", "y"]\nspec = 1\ncode_parts = 2\n',
    }


def check_units():
    """(name, whether it is as expected) for the units that a change in a small core judges."""
    old, everything = small_core(), "abcde"
    spec, lib, wiring, trusted = "core/src/{}/spec.rs", "core/src/lib.rs", "core/src/statements.rs", "trusted.toml"

    def add(path, text):
        return {path: old.get(path, "") + text}

    def move(unit, name):
        return {path: None for path in old if f"/{unit}/" in path} | {path.replace(f"/{unit}/", f"/{name}/"): text
                                                                      for path, text in old.items() if f"/{unit}/" in path}
    for name, change, expect in (
        ("a-unit-that-nobody-uses-runs-alone", add(spec.format("e"), "// x\n"), "e"),
        ("a-unit-runs-the-units-that-use-it-also-through-others", add(spec.format("a"), "// x\n"), "abcd"),
        ("a-unit-does-not-run-the-units-that-it-uses", add(spec.format("d"), "// x\n"), "d"),
        ("a-statement-runs-the-units-that-name-it", add("statements/c/c_holds.rs", "// x\n"), "cd"),
        ("a-mutant-runs-its-unit", add("mutants/e/other.rs", "// x\n"), "e"),
        ("a-deleted-file-counts", {"mutants/e/wrong.rs": None}, "e"),
        ("a-removed-link-still-counts", {spec.format("a"): "// x\n", spec.format("b"): "// no link\n"}, "abcd"),
        ("a-removed-link-counts-on-the-side-that-lost-it", {spec.format("d"): "// no link\n"}, "d"),
        ("a-new-link-counts", {**add(spec.format("e"), "use crate::a::spec::*;\n"), **add("mutants/a/new.rs", "// x\n")}, everything),
        ("a-new-unit-runs-alone", new_unit(old, "f"), "f"),
        ("a-new-unit-runs-alone-also-when-it-uses-another", new_unit(old, "f", "use crate::a::spec::*;\n"), "f"),
        ("an-entry-in-trusted-toml-runs-its-unit", {trusted: old[trusted].replace('unit = "e"\n', 'unit = "e"\ncode = 1\n')}, "e"),
        ("the-lines-of-a-unit-in-the-wiring-run-it", {wiring: old[wiring].replace(
            '#[path = "../../statements/e/e_holds.rs"]\npub mod e_holds;\npub use e_holds::*;\n', "")}, "e"),
        ("a-line-moved-in-the-wiring-with-the-wrong-form-runs-everything", {wiring: old[wiring].replace(
            "pub use e_holds::*;", "pub use e_holds::e_holds;")}, everything),
        ("another-line-in-a-shared-file-runs-everything", add(lib, "macro_rules! m { () => {} }\n"), everything),
        ("another-table-in-trusted-toml-runs-everything", add(trusted, "[shown]\npaths = []\n"), everything),
        ("a-text-with-a-unit-runs-the-unit", {**add(spec.format("e"), "// x\n"), "proposals/1.md": "x"}, "e"),
        ("a-script-with-a-unit-runs-everything", {**add(spec.format("e"), "// x\n"), "scripts/run_mutants.py": "x"}, everything),
        ("a-file-beside-the-units-runs-everything", {"core/src/extra.rs": "// x\n"}, everything),
        ("a-manifest-of-the-core-runs-everything", {"core/Cargo.toml": "x"}, everything),
        ("a-deleted-unit-runs-everything-else", {p: None for p in old if "/e/" in p}, "abcd"),
        ("a-renamed-unit-runs-everything", move("e", "g"), "abcdg"),
        *((f"a-hidden-name-runs-everything-{k}", add(spec.format("e"), text), everything) for k, text in enumerate((
            "use crate::{a::spec::*};\n", "use super::super::a;\n", "use crate as c;\n", "use crate::r#a::spec::*;\n",
            'include!("../a/spec.rs");\n', '#[path = "../a/spec.rs"]\nmod x;\n', '#[cfg_attr(all(), path = "../a/spec.rs")]\nmod x;\n',
            "extern crate self as c;\n", "use crate::*;\n", "use crate::unknown::x;\n"))),
        ("a-hidden-name-in-another-unit-runs-everything", {**add(spec.format("d"), "use crate::{a};\n"),
                                                           **add(spec.format("a"), "// x\n")}, everything),
    ):
        with tempfile.TemporaryDirectory() as tmp:
            repo, source = Path(tmp) / "repo", Path(tmp) / "source"
            subprocess.run(["git", "init", "-q", str(repo)], check=True)
            shas = []
            for files in (old, old | change):
                shutil.rmtree(source, ignore_errors=True)
                for path, text in files.items():
                    if text is not None:
                        (source / path).parent.mkdir(parents=True, exist_ok=True)
                        (source / path).write_text(text)
                shas.append(commit_tree(repo, source, {}, "x"))
            units, why = affected(repo, shas[0], changed_files(repo, shas[0]))
        yield f"units/{name}" + ("" if units == list(expect) else f": {units}: {why}"), units == list(expect)

    jobs = [(j["unit"], j["step"], j["part"], j["parts"], j["functions"]) for j in unit_jobs(old, ["a"])]
    yield "units/a-job-for-each-part-of-each-step", jobs == [("a", "spec", 1, 1, "x y"), ("a", "code", 1, 2, "x y"),
                                                             ("a", "code", 2, 2, "x y")]
    try:
        unit_jobs(old, ["no-entry"])
        yield "units/a-unit-without-an-entry-is-refused", False
    except SystemExit:
        yield "units/a-unit-without-an-entry-is-refused", True
    empty = run_gate("mutant-count", CONTROLS / "mutant-count/reject-no-generated/head", None, None, ["u"])
    yield "units/a-unit-that-had-to-run-and-made-no-mutants-fails", any("fewer than" in f for f in empty)
    other = run_gate("mutant-count", CONTROLS / "mutant-count/accept-enough/head", None, None, ["u", "missing"])
    yield "units/a-unit-to-count-without-an-entry-fails", any("the unit missing has 0" in f for f in other)
    here = Path(__file__).resolve().parent.parent
    real = tree(here, "HEAD")
    yield "units/this-core-has-an-entry-for-each-unit", len(unit_jobs(real, ["events", "unit_loop"])) >= 4


def main():
    failed = 0
    for name, ok in [*check_parts(), *check_changes(), *check_progress(), *check_evidence(), *check_evidence_of_a_stack(), *check_links(), *check_units()]:
        print(f"{'ok  ' if ok else 'FAIL'}  {name}")
        failed += not ok
    for gate in GATES:
        cases = sorted(p for p in (CONTROLS / gate).iterdir() if p.is_dir()) if (CONTROLS / gate).is_dir() else []
        if not any((c / "expect").read_text().startswith("reject") for c in cases):
            print(f"FAIL  {gate}: has no negative control")
            failed += 1
        for case in cases:
            ok, findings = run_case(gate, case)
            print(f"{'ok  ' if ok else 'FAIL'}  {gate}/{case.name}")
            if not ok:
                failed += 1
                for f in findings or ["(no findings)"]:
                    print(f"      {f}")
    print(f"\n{failed} control(s) failed" if failed else "\nall controls behave as expected")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
