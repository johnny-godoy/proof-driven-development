"""Gate: a change that a person could see says how it is shown (proposal 0015).

trusted.toml names the paths that this is about:

    [shown]
    paths = ["driver/src/", ...]       # a path that ends in "/" is a directory

When the change since the base revision touches one of them, at least one commit since then must have one of these
lines among its trailers (the last paragraph of the message). Each such line must be correct:

    Shown-By: evidence/<name>.sh             this script makes the recording or the live page
    Shown-By: nothing to see, <reason>

The gate prints each reason, so a person can disagree. It cannot judge whether the reason is true.

    python3 stage0/gate_shown.py --base REV

prints the scripts that the commits name, one on each line, so CI can run them again.
"""

import argparse
import re
import sys
import tomllib
from pathlib import Path

from lib import git

SCRIPT = re.compile(r"evidence/[A-Za-z0-9][A-Za-z0-9._-]*\.sh")
NOTHING = re.compile(r"nothing to see, *(\S.*)")


def lines_since(repo, base):
    out = git(repo, "log", "--format=%(trailers:key=Shown-By,valueonly,unfold)", f"{base}..HEAD")
    return list(dict.fromkeys(line.strip() for line in out.splitlines() if line.strip()))


def is_script(repo, line):
    path = Path(repo) / line
    return bool(SCRIPT.fullmatch(line)) and path.is_file() and not path.is_symlink()


def check(repo, base):
    path = Path(repo) / "trusted.toml"
    paths = tomllib.loads(path.read_text()).get("shown", {}).get("paths") if path.exists() else None
    if not paths:
        return ["trusted.toml: [shown] needs the list `paths`"]
    if base is None:
        return []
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
        findings.append(f"no commit has a Shown-By line, but {seen[0]} changed: say how the change is shown (proposal 0015)")
    return findings


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    base = ap.parse_args().base
    repo = Path(__file__).resolve().parent.parent
    for line in lines_since(repo, base):
        if is_script(repo, line):
            print(line)
    sys.exit(0)
