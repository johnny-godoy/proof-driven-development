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
"""

import re
import shutil
import subprocess
import tempfile
from pathlib import Path

from lib import CORE, check_verus_version, files_at, header, read, run_verus

DIFF_PATH = re.compile(r"^(?:\+\+\+|---) (?:a/|b/)?(\S+)", re.M)


def check(repo, base):
    patches = files_at(repo, None, "mutants", ".patch")
    if not patches:
        return []
    findings = check_verus_version()
    if findings:
        return findings
    for path in patches:
        text = read(repo, path)
        h = header(text)
        for field in ("mutant", "statement", "input"):
            if not h.get(field):
                findings.append(f"{path}: header pdd-{field} is missing")
        if h.get("statement") and not (Path(repo) / h["statement"]).exists():
            findings.append(f"{path}: statement {h['statement']} does not exist")
        touched = {p for p in DIFF_PATH.findall(text) if p != "/dev/null"}
        if not touched or any(not p.startswith(CORE + "/") for p in touched):
            findings.append(f"{path}: a mutant may change only files under {CORE}/")
            continue
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp) / "tree"
            shutil.copytree(repo, work, ignore=shutil.ignore_patterns(".git"))
            r = subprocess.run(["git", "apply", str(work / path)],
                               cwd=work, capture_output=True, text=True)
            if r.returncode != 0:
                findings.append(f"{path}: patch does not apply: {r.stderr.strip()}")
                continue
            status, out = run_verus(work)
        if status == "pass":
            findings.append(f"{path}: SURVIVOR: the mutant verifies against the current statements")
        elif status != "verify-fail":
            findings.append(f"{path}: the mutant does not reach verification ({status}); not a rejection")
    return findings
