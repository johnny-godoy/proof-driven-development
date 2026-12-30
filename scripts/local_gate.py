#!/usr/bin/env python3
"""Run one gate of this repository for the driver (proposal 0010, part 3).

    python3 {base}/scripts/local_gate.py stage0 GATE...
    python3 {base}/scripts/local_gate.py driver-tests

The driver starts this file from a clean checkout of the base commit, the
directory {base}. The working directory is either the candidate, a git
worktree, or a negative control, a directory below {base}/.pdd/controls/.

Exit code 0 is pass and 1 is fail. Everything else, a crash of this script
included, means that the gate gave no result, and the driver reads it as
unknown.

A negative control exits with 1 only when the gate rejects it for the reason
that the control names. A rejection for another reason, such as a missing
tool, exits with 2, so it never counts as a working gate.

- A stage 0 control holds the file `case`, one line `<gate>/<control>`: a
  control of stage0/controls/, which the stage 0 self-test runs too.
- A driver-tests control holds `head/`, files to put over a copy of {base},
  and `expect`, text that the output of the tests must contain.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BASE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(BASE / "stage0"))
sys.dont_write_bytecode = True

PASS, FAIL, NO_RESULT = 0, 1, 2


def stage0_control(control, gates):
    import selftest

    gate, name = (control / "case").read_text().strip().split("/")
    if gate not in gates:
        print(f"the control is about {gate}, which this gate does not run")
        return NO_RESULT
    case = selftest.CONTROLS / gate / name
    if not (case / "expect").read_text().startswith("reject"):
        print(f"{gate}/{name} is not a negative control")
        return NO_RESULT
    rejected, findings = selftest.run_case(gate, case)
    print("\n".join(findings))
    if rejected:
        return FAIL
    return NO_RESULT if findings else PASS


def stage0(candidate, gates):
    from run import run_gate

    base = os.environ["PDD_BASE_COMMIT"]
    code = PASS
    for gate in gates:
        findings = run_gate(gate, candidate, base)
        print(f"{'FAIL' if findings else 'pass'}  {gate}")
        for f in findings:
            print(f"      {f}")
        if any("gate crashed:" in f for f in findings):
            return NO_RESULT
        if findings:
            code = FAIL
    return code


def cargo_test(tree):
    """Run the driver's tests in `tree`. Returns (exit code, output)."""
    r = subprocess.run(
        ["cargo", "test", "--locked", "-p", "pdd-driver"],
        cwd=tree, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
    )
    print(r.stdout)
    # Cargo exits with 101 when a test fails or the code does not compile.
    return {0: PASS, 101: FAIL}.get(r.returncode, NO_RESULT), r.stdout


def driver_tests_control(control):
    with tempfile.TemporaryDirectory() as tmp:
        tree = Path(tmp) / "tree"
        shutil.copytree(BASE, tree, symlinks=True)
        shutil.copytree(control / "head", tree, dirs_exist_ok=True)
        code, output = cargo_test(tree)
    if code == FAIL and (control / "expect").read_text().strip() not in output:
        print("the tests failed for another reason than the one that the control names")
        return NO_RESULT
    return code


def main(args):
    here = Path.cwd().resolve()
    # Decided by the place, not by what the directory holds: a candidate cannot pass for a control.
    is_control = (BASE / ".pdd" / "controls") in here.parents
    if args[:1] == ["stage0"] and len(args) > 1:
        return stage0_control(here, args[1:]) if is_control else stage0(here, args[1:])
    if args == ["driver-tests"]:
        return driver_tests_control(here) if is_control else cargo_test(here)[0]
    print(__doc__)
    return NO_RESULT


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Exception as e:  # Python exits with 1 on an exception, which would read as fail.
        print(f"the gate crashed: {e!r}")
        sys.exit(NO_RESULT)
