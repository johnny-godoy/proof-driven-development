"""Gate: frozen statements do not change.

A statement file under statements/ carries `pdd-status:` in its header.
LOCKED statuses are `provisional` and `frozen`. For a locked file:

1. Its header has `pdd-sha256:`, and that value equals the hash of the file
   without its mutable header lines (status, stale, sha256).
2. If the file was locked at the base revision, it still exists, its hash is
   unchanged, and its status moved only along ALLOWED_MOVES.

So the only edit to a locked statement is a status change by the auditor,
and a reopened statement can change in a later pull request.
"""

from lib import STATEMENTS, files_at, header, read, show, statement_hash

STATUSES = {"draft", "red", "provisional", "frozen", "reopened"}
LOCKED = {"provisional", "frozen"}
ALLOWED_MOVES = {
    "provisional": {"provisional", "frozen", "reopened"},
    "frozen": {"frozen", "reopened"},
}


def check(repo, base):
    findings = []
    for path in files_at(repo, None, STATEMENTS, ".rs"):
        text = read(repo, path)
        h = header(text)
        status = h.get("status")
        if status not in STATUSES:
            findings.append(f"{path}: pdd-status is {status!r}, expected one of {sorted(STATUSES)}")
            continue
        if status in LOCKED and h.get("sha256") != statement_hash(text):
            findings.append(f"{path}: locked statement does not match its pdd-sha256 (missing or wrong)")
    if base is None:
        return findings
    for path in files_at(repo, base, STATEMENTS, ".rs"):
        old = show(repo, base, path)
        old_status = header(old).get("status")
        if old_status not in LOCKED:
            continue
        try:
            new = read(repo, path)
        except FileNotFoundError:
            findings.append(f"{path}: locked statement was deleted")
            continue
        new_status = header(new).get("status")
        if new_status not in ALLOWED_MOVES[old_status]:
            findings.append(f"{path}: status moved from {old_status} to {new_status}")
        if statement_hash(new) != statement_hash(old):
            findings.append(f"{path}: locked statement content changed since the base")
    return findings
