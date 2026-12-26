"""Gate: every archived mutant is still rejected.

An archived mutant is a patch file mutants/<unit>/<id>.patch. Its preamble
(the lines before the diff, which git apply ignores) has the header lines

    # pdd-mutant: <unit>/<id>
    # pdd-statement: <path of the statement that killed it>
    # pdd-input: <the distinguishing input, in words>

For each mutant the gate copies the working tree, applies the patch and runs
the pinned Verus with --no-cheating. The mutant must change only core/, must
apply cleanly, and must fail verification with at least one verification
error. A compile error is not a rejection, because it says nothing about the
statements.

What this shows: an archived mutant that verifies is a survivor, so the
statements regressed. What it does not show: a verification failure may come
from a proof that is hard, not from a refutation. The kill evidence that the
method requires (a refutation at the distinguishing input) is the loop's
job, not this gate's.

CI shares the mutants between several jobs, and each one judges its part
(proposal 0016). The self-test checks that no mutant is lost between them.
"""

import re
import shutil
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from lib import CORE, check_verus_version, files_at, header, read, run_verus

DIFF_PATH = re.compile(r"^(?:\+\+\+|---) (?:a/|b/)?(\S+)", re.M)


# Verus uses several processor cores itself, so more at once is not faster (proposal 0016).
AT_ONCE = 2


def part_of(items, part):
    """The items that part (k, n) judges: every n-th one, from number k on. The parts 1 to n hold each item once."""
    k, n = part
    if not 1 <= k <= n:
        raise ValueError(f"there is no part {k} of {n}")
    return items[k - 1::n]


def judge(repo, path):
    """The findings about one mutant."""
    findings = []
    text = read(repo, path)
    h = header(text)
    for field in ("mutant", "statement", "input"):
        if not h.get(field):
            findings.append(f"{path}: header pdd-{field} is missing")
    if h.get("statement") and not (Path(repo) / h["statement"]).exists():
        findings.append(f"{path}: statement {h['statement']} does not exist")
    touched = {p for p in DIFF_PATH.findall(text) if p != "/dev/null"}
    if not touched or any(not p.startswith(CORE + "/") for p in touched):
        return [*findings, f"{path}: a mutant may change only files under {CORE}/"]
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "tree"
        shutil.copytree(repo, work, ignore=shutil.ignore_patterns(".git"))
        r = subprocess.run(["git", "apply", str(work / path)],
                           cwd=work, capture_output=True, text=True)
        if r.returncode != 0:
            return [*findings, f"{path}: patch does not apply: {r.stderr.strip()}"]
        status, _ = run_verus(work)
    if status == "pass":
        findings.append(f"{path}: SURVIVOR: the mutant verifies against the current statements")
    elif status != "verify-fail":
        findings.append(f"{path}: the mutant does not reach verification ({status}); not a rejection")
    return findings


def check(repo, base, part=(1, 1)):
    patches = part_of(files_at(repo, None, "mutants", ".patch"), part)
    if not patches:
        return []
    findings = check_verus_version()
    if findings:
        return findings
    with ThreadPoolExecutor(AT_ONCE) as pool:
        # An exception in a thread comes out here, so a crash is never a pass.
        return [f for found in pool.map(lambda path: judge(repo, path), patches) for f in found]
