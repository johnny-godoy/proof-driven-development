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
"""

import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from changed import JOBS, changed_files, needed, verdict  # noqa: E402
from gate_mutants import part_of  # noqa: E402
from run import GATES, run_gate  # noqa: E402

CONTROLS = Path(__file__).resolve().parent / "controls"
WORKFLOW = Path(__file__).resolve().parent.parent / ".github/workflows/stage0.yml"
PARTS = [(k, 3) for k in (1, 2, 3)]


def commit_tree(repo, src, subs, message):
    for p in repo.iterdir():
        if p.name != ".git":
            shutil.rmtree(p) if p.is_dir() else p.unlink()
    for f in src.rglob("*"):
        if f.is_file():
            dest = repo / f.relative_to(src)
            dest.parent.mkdir(parents=True, exist_ok=True)
            text = f.read_text()
            for k, v in subs.items():
                text = text.replace(k, v)
            dest.write_text(text)
    git = ["git", "-C", str(repo), "-c", "user.name=stage0", "-c", "user.email=stage0@invalid"]
    subprocess.run([*git, "add", "-A"], check=True, capture_output=True)
    subprocess.run([*git, "commit", "--allow-empty", "-qm", message], check=True, capture_output=True)
    return subprocess.run([*git, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()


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
    if len(needs) != 1 or {n.strip() for n in needs[0].split(",")} != set(jobs) - {"stage0"}:
        problems.append("the job stage0 does not need every other job")
    if "\n    if: always()\n" not in "\n" + last or "\n        run: python3 stage0/changed.py --verdict\n" not in last:
        problems.append("the job stage0 can be skipped, and GitHub may take that for a pass")
    if re.findall(r"stage0/run\.py (.*)$", last, re.M) != ['--base "$BASE" --except mutants --except mutant-count']:
        problems.append("the job stage0 does not run every gate except the ones of the mutants")
    if "python3 stage0/run.py --gate mutant-count\n" not in mutants:
        problems.append("the job mutants does not count the mutants")
    if 'if git show "$BASE:stage0/changed.py" > "$RUNNER_TEMP/changed.py"; then\n' not in jobs.get("changes", ""):
        problems.append("the job changes does not take the lists from the base branch")
    for job, group in JOBS.items():
        if re.findall(r"^    if: (.*)$", jobs.get(job, ""), re.M) != [f"needs.changes.outputs.{group} == 'true'"]:
            problems.append(f"the job {job} does not run exactly when the group {group} needs it")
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
        ("the-parts-are-not-needed", "driver, plugin, mutants]", "driver, plugin]", "need every other job"),
        ("the-last-job-can-be-skipped", "    if: always()\n", "", "can be skipped"),
        ("the-last-job-forgets-a-gate", "--except mutant-count", "--except mutant-count --except verify", "every gate except"),
        ("nobody-counts-the-mutants", "          python3 stage0/run.py --gate mutant-count\n", "", "does not count"),
        ("the-change-brings-its-own-lists", 'git show "$BASE:stage0', 'git show "HEAD:stage0', "from the base branch"),
        ("the-mutants-never-run", "outputs.mutants == 'true'", "outputs.mutants == 'yes'", "exactly when"),
        ("the-driver-asks-for-the-wrong-group", "outputs.rest == 'true'", "outputs.mutants == 'true'", "exactly when"),
        ("a-part-may-fail", "    name: \"mutants ", "    continue-on-error: true\n    name: \"mutants ", "may fail"),
    ):
        broken = text.replace(old, new)
        yield f"workflow/reject-{name}", broken != text and any(reason in p for p in workflow_problems(broken))


def check_changes():
    """(name, whether it is as expected) for what a change runs, and for which ends of the jobs count."""
    text, driver, everything = (False, False), (False, True), (True, True)
    for name, paths, expect in (
        ("a-proposal-runs-no-slow-job", ["proposals/0017-x.md", "CLAUDE.md"], text),
        ("the-driver-runs-no-mutants", ["driver/src/run.rs", "decisions/0001-x.md"], driver),
        ("one-core-file-runs-everything", ["proposals/0017-x.md", "core/src/lib.rs"], everything),
        ("the-method-runs-everything", ["docs/method.md"], everything),
        ("a-file-on-no-list-runs-everything", ["new-kind-of-file"], everything),
        ("a-name-that-only-starts-the-same-runs-everything", ["CLAUDE.md.rs"], everything),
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


def main():
    failed = 0
    for name, ok in [*check_parts(), *check_changes()]:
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
