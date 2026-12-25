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
"""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from run import GATES, run_gate  # noqa: E402

CONTROLS = Path(__file__).resolve().parent / "controls"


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
    if expect == "accept":
        return not findings, findings
    return any(reason in f for f in findings), findings


def main():
    failed = 0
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
