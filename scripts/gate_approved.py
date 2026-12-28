#!/usr/bin/env python3
"""Gate of a project: the text that the owner approved for a unit does not change (proposal 0021).

    python3 {base}/.pdd/tools/gate_approved.py

The driver starts this file from a clean checkout of the base branch, the directory {base}. The working directory is the
candidate, and PDD_STEP_BASE is the commit that it is compared with. Or the working directory is an example of bad work below
{base}/.pdd/controls/.

A statement is approved when its header in the base says `pdd-status: frozen`, which the driver writes when a unit is finished.
Then the statement stays as it is. When every statement of a unit is approved, these stay too, because the owner read them
together:

- the spec, core/src/UNIT/spec.rs, which gives the statements their meaning;
- the mutants of the red team, mutants/UNIT/, which show that the statements can refuse something.

To change them, first merge a change that only writes `pdd-status: reopened` into the statements of the unit. A person sees that
line in the pull request, and the next one can change the text. A provisional statement can change, because the owner still reads
its last version before the unit is finished. The hash in the header must fit the text for both kinds.

What this does not show: that a person approved a text that is marked as frozen for the first time.

An example of bad work is a file control.toml. It changes the finished unit in example_unit/, which is beside this script:

    expect = "a part of the finding"
    delete = ["a file"]
    [files]                         # files to write
    "a file" = "..."
    [[edit]]                        # changes, each at a text that occurs once
    file = "..."
    old = "..."
    new = "..."

Exit code 0 is pass and 1 is fail. Everything else means that the gate gave no result. An example that is refused for another
reason than the expected one exits with 2.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "stage0")]  # in a project, everything is in HERE
sys.dont_write_bytecode = True
from lib import commit_tree, files_at, header, project_of, show, statement_hash  # noqa: E402

PASS, FAIL, NO_RESULT = 0, 1, 2
APPROVED = "frozen"
HOW = "To change it, first merge a change that only sets `pdd-status: reopened` in the statements of the unit"


def text_at(repo, path):
    """The text of a file in the working tree. A link is no text, because it could point anywhere."""
    file = Path(repo) / path
    return file.read_text() if file.is_file() and not file.is_symlink() else None


def check(repo, base):
    findings = []
    for path in files_at(repo, None, "statements", ".rs"):
        text = text_at(repo, path) or ""
        if header(text).get("status") in ("provisional", APPROVED) and header(text).get("sha256") != statement_hash(text):
            findings.append(f"{path}: the hash in its header does not fit its text")
    units = {}  # each statement at the base, by the directory that it is in
    for path in files_at(repo, base, "statements", ".rs"):
        units.setdefault(Path(path).parent.name, {})[path] = show(repo, base, path)
    for unit, statements in units.items():
        approved = {path: old for path, old in statements.items() if header(old).get("status") == APPROVED}
        for path, old in approved.items():
            new = text_at(repo, path)
            status = header(new or "").get("status")
            if new is None:
                findings.append(f"{path}: an approved statement is gone. {HOW}")
            elif statement_hash(new) != statement_hash(old):
                findings.append(f"{path}: an approved statement changed. {HOW}")
            elif status not in (APPROVED, "reopened"):
                findings.append(f"{path}: an approved statement can become `reopened`, but not {status!r}")
            elif status == "reopened":
                print(f"{path} is reopened, so its approval ends with this change")
        if len(approved) < len(statements):
            continue
        for path in [f"core/src/{unit}/spec.rs", *files_at(repo, base, f"mutants/{unit}/", ".rs")]:
            old = show(repo, base, path)
            if old is not None and text_at(repo, path) != old:
                findings.append(f"{path}: it belongs to the approved text of the unit {unit}, and it changed. {HOW}")
    return findings


def control(directory):
    case = tomllib.loads((directory / "control.toml").read_text())
    with tempfile.TemporaryDirectory() as tmp:
        repo, head = Path(tmp) / "repo", Path(tmp) / "head"
        subprocess.run(["git", "init", "-q", repo], check=True)
        shutil.copytree(HERE / "example_unit", head)
        base = commit_tree(repo, head, {}, "base")
        for name in case.get("delete", []):
            (head / name).unlink()
        for name, text in case.get("files", {}).items():
            (head / name).write_text(text)
        for edit in case.get("edit", []):
            text = (head / edit["file"]).read_text()
            if text.count(edit["old"]) != 1:
                print(f"{edit['file']}: the text of the edit is there {text.count(edit['old'])} times")
                return NO_RESULT
            (head / edit["file"]).write_text(text.replace(edit["old"], edit["new"]))
        commit_tree(repo, head, {}, "head")
        findings = check(repo, base)
    print("\n".join(findings))
    if not findings:
        return PASS
    return FAIL if any(case["expect"] in f for f in findings) else NO_RESULT


def main():
    here = Path.cwd().resolve()
    # Decided by the place, so a candidate cannot pass for an example.
    if project_of(__file__) / ".pdd" / "controls" in here.parents:
        return control(here)
    base = os.environ.get("PDD_STEP_BASE")
    if not base:
        print("PDD_STEP_BASE names no commit, so nothing says what changed")
        return NO_RESULT
    findings = check(here, base)
    print("\n".join(findings) or "pass")
    return FAIL if findings else PASS


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Exception as e:  # Python exits with 1 on an exception, which would read as fail.
        print(f"the gate crashed: {e!r}")
        sys.exit(NO_RESULT)
