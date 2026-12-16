"""Gate: the verified core verifies with proof shortcuts banned.

Runs the pinned Verus with --no-cheating on core/src/lib.rs. That flag
rejects assume, admit, external_body, axiom fns and assume_specification.
The gate also fails when the installed Verus is not the pinned version.
It also fails when a statement file under statements/ is not included in
the core crate by a #[path] attribute, because Verus never reads such a file.
The gate passes with a note when there is no core crate yet.
"""

import re
from pathlib import Path

from lib import CORE, STATEMENTS, check_verus_version, files_at, read, run_verus

PATH_ATTR = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')


def not_included(repo):
    """Statement files that no #[path] attribute in core/ points at."""
    root = Path(repo).resolve()
    included = set()
    for path in files_at(repo, None, CORE, ".rs"):
        for target in PATH_ATTR.findall(read(repo, path)):
            included.add(str((root / path).parent.joinpath(target).resolve().relative_to(root)))
    return [p for p in files_at(repo, None, STATEMENTS, ".rs") if p not in included]


def check(repo, base):
    findings = check_verus_version()
    if findings:
        return findings
    findings = [f"verify: {p} is not included in the core crate" for p in not_included(repo)]
    status, out = run_verus(repo)
    if status == "absent" and findings:
        return findings
    if status == "absent":
        print("verify: no core/src/lib.rs yet; nothing to verify")
        return []
    if status != "pass":
        tail = "\n".join(out.strip().splitlines()[-15:])
        findings.append(f"verify: Verus result is {status}:\n{tail}")
    return findings
