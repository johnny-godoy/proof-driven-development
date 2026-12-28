"""Gate: a change that a person could see says how it is shown (proposal 0015).

trusted.toml names the paths that this is about:

    [shown]
    paths = ["driver/src/", ...]       # a path that ends in "/" is a directory

When the change since the base revision touches one of them, at least one commit since then must have one of these
lines among its trailers (the last paragraph of the message). Each such line must be correct:

    Shown-By: evidence/<name>.sh             this script makes the recording or the live page
    Shown-By: nothing to see, <reason>

A change that takes a path off the list still needs the line. The gate prints each reason, so a person can disagree. It cannot judge whether the reason is true.

    python3 stage0/gate_shown.py --base REV

prints the scripts that the commits name, one on each line, so CI can run them again.

    python3 .pdd/tools/gate_shown.py gate

is the gate in a project from the template (proposal 0021). PDD_STEP_BASE is the base revision. An example of bad work has no git
history: its directories base/ and head/ are the two versions, and the file message is the commit message.
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

from lib import commit_tree, git, project_of, show

SCRIPT = re.compile(r"evidence/[A-Za-z0-9][A-Za-z0-9._-]*\.sh")
NOTHING = re.compile(r"nothing to see, *(\S.*)")


def lines_since(repo, base):
    out = git(repo, "log", "--format=%(trailers:key=Shown-By,valueonly,unfold)", f"{base}..HEAD")
    return list(dict.fromkeys(line.strip() for line in out.splitlines() if line.strip()))


def is_script(repo, line):
    path = Path(repo) / line
    return bool(SCRIPT.fullmatch(line)) and path.is_file() and not path.is_symlink()


def listed(text):
    return tomllib.loads(text or "").get("shown", {}).get("paths") or []


def check(repo, base):
    path = Path(repo) / "trusted.toml"
    paths = listed(path.read_text() if path.exists() else "")
    if not paths:
        return ["trusted.toml: [shown] needs the list `paths`"]
    if base is None:
        return []
    paths = {*paths, *listed(show(repo, base, "trusted.toml"))}
    findings = []
    lines = lines_since(repo, base)
    for line in lines:
        reason = NOTHING.fullmatch(line)
        if reason:
            print(f"      nothing to see, says a commit: {reason[1]}")
        elif not is_script(repo, line):
            findings.append(f"Shown-By: {line}: name a script evidence/<name>.sh that exists, or write: nothing to see, <reason>")
    # Without rename detection, a file that moves out of a listed directory still counts as a change there.
    changed = git(repo, "diff", "--name-only", "--no-renames", "-z", base, "HEAD").split("\0")
    seen = [f for f in changed if f and any(f.startswith(p) if p.endswith("/") else f == p for p in paths)]
    if seen and not lines:
        findings.append(f"no commit has a Shown-By line, but {seen[0]} changed: say how the change is shown")
    return findings


def as_gate(tree, base):
    """The findings about a project, or about an example of bad work."""
    if (tree / ".git").exists() or not (tree / "base").is_dir():
        return check(tree, base) if base else ["PDD_STEP_BASE names no commit, so nothing says what changed"]
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["git", "init", "-q", tmp], check=True)
        message = tree / "message"
        base = commit_tree(Path(tmp), tree / "base", {}, "base")
        commit_tree(Path(tmp), tree / "head", {}, message.read_text() if message.exists() else "head")
        return check(tmp, base)


if __name__ == "__main__":
    if sys.argv[1:] == ["gate"]:
        found = as_gate(Path.cwd(), os.environ.get("PDD_STEP_BASE"))
        print("\n".join(found))
        sys.exit(1 if found else 0)
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    base = ap.parse_args().base
    repo = project_of(__file__)
    for line in lines_since(repo, base):
        if is_script(repo, line):
            print(line)
    sys.exit(0)
