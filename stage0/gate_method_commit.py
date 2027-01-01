"""Gate: each statement and extraction names a version of the method.

Every file under statements/ and extractions/ has two header lines:

    pdd-method-commit: <full commit hash>
    pdd-stale: true | false

The method is docs/method.md, an index, with the files in docs/method/ (proposal
0019). Its text is these files, joined in the order of the index. The commit must
exist, be an ancestor of HEAD and change one of these files, so it names a real
version of the method. `pdd-stale` must be true exactly when the text at HEAD
differs from the text at that commit.

The index must link to each file in docs/method/ exactly once. Without this, a
rule could be in a file that no check reads.
"""

import re

from lib import EXTRACTIONS, METHOD, METHOD_FILES, STATEMENTS, files_at, git, header, method_index, method_text, read

FULL_HASH = re.compile(r"^[0-9a-f]{40}$")


def method_versions(repo):
    """The commits that changed a file of the method, reachable from HEAD."""
    return set(git(repo, "log", "--format=%H", "HEAD", "--", METHOD, METHOD_FILES).split())


def index_problems(repo, rev):
    """What is wrong between the index and the files of the method."""
    _, linked, there = method_index(repo, rev)
    findings = [f"{path}: {METHOD} does not link to this file" for path in there if path not in linked]
    findings += [f"{METHOD}: it links to {path}, which is not there" for path in linked if path not in there]
    twice = sorted({path for path in linked if linked.count(path) > 1})
    return findings + [f"{METHOD}: it links to {path} more than once" for path in twice]


def check(repo, base):
    findings = index_problems(repo, "HEAD")
    versions = method_versions(repo)
    texts = {"HEAD": method_text(repo, "HEAD")}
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
            findings.append(f"{path}: {commit[:12]} is not a commit of {METHOD} or {METHOD_FILES} reachable from HEAD")
            continue
        if commit not in texts:
            texts[commit] = method_text(repo, commit)
        changed = texts[commit] != texts["HEAD"]
        if changed and stale != "true":
            findings.append(f"{path}: the method changed after {commit[:12]}; mark it pdd-stale: true")
        if not changed and stale != "false":
            findings.append(f"{path}: the method has not changed since {commit[:12]}; pdd-stale must be false")
    return findings

