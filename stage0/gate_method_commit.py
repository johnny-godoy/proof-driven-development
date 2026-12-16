"""Gate: each statement and extraction names a version of the method.

Every file under statements/ and extractions/ has two header lines:

    pdd-method-commit: <full commit hash>
    pdd-stale: true | false

The commit must exist, be an ancestor of HEAD and change docs/method.md, so
it names a real version of the method. `pdd-stale` must be true exactly when
docs/method.md at HEAD differs from docs/method.md at that commit.
"""

import re

from lib import EXTRACTIONS, METHOD, STATEMENTS, files_at, git, header, read

FULL_HASH = re.compile(r"^[0-9a-f]{40}$")


def method_versions(repo):
    """The commits that changed docs/method.md, reachable from HEAD."""
    return set(git(repo, "log", "--format=%H", "HEAD", "--", METHOD).split())


def blob(repo, rev):
    return git(repo, "rev-parse", f"{rev}:{METHOD}", check=False).strip()


def check(repo, base):
    findings = []
    versions = method_versions(repo)
    head_method = blob(repo, "HEAD")
    paths = files_at(repo, None, STATEMENTS, "") + files_at(repo, None, EXTRACTIONS, "")
    for path in paths:
        if path.endswith(".gitkeep"):
            continue
        h = header(read(repo, path))
        commit, stale = h.get("method-commit"), h.get("stale")
        if commit is None or not FULL_HASH.match(commit):
            findings.append(f"{path}: pdd-method-commit is missing or not a full commit hash")
            continue
        if stale not in ("true", "false"):
            findings.append(f"{path}: pdd-stale must be true or false")
            continue
        if commit not in versions:
            findings.append(f"{path}: {commit[:12]} is not a commit of {METHOD} reachable from HEAD")
            continue
        changed = blob(repo, commit) != head_method
        if changed and stale != "true":
            findings.append(f"{path}: {METHOD} changed after {commit[:12]}; mark it pdd-stale: true")
        if not changed and stale != "false":
            findings.append(f"{path}: {METHOD} has not changed since {commit[:12]}; pdd-stale must be false")
    return findings

