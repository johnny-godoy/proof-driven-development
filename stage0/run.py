"""Run the stage 0 gates on a repository.

    python3 stage0/run.py [--repo PATH] [--base REV] [--gate NAME ...]

Exit status 0 when every gate passes, 1 when any gate reports a finding or
crashes. A crash counts as a failure, never as a pass.
"""

import argparse
import sys
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import gate_axioms  # noqa: E402
import gate_diff  # noqa: E402
import gate_frozen  # noqa: E402
import gate_method_commit  # noqa: E402
import gate_mutant_count  # noqa: E402
import gate_mutants  # noqa: E402
import gate_shown  # noqa: E402
import gate_verify  # noqa: E402

# Cheap gates first, as the method orders gates by cost.
GATES = {
    "frozen": gate_frozen,
    "method-commit": gate_method_commit,
    "shown": gate_shown,
    "axioms": gate_axioms,
    "diff": gate_diff,
    "verify": gate_verify,
    "mutant-count": gate_mutant_count,
    "mutants": gate_mutants,
}


def run_gate(name, repo, base):
    """Return the findings of one gate; a crash becomes a finding."""
    try:
        return GATES[name].check(repo, base)
    except Exception:
        return [f"{name}: gate crashed:\n{traceback.format_exc()}"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    ap.add_argument("--base", default=None)
    ap.add_argument("--gate", action="append", choices=sorted(GATES))
    args = ap.parse_args()
    failed = False
    for name in args.gate or GATES:
        findings = run_gate(name, Path(args.repo).resolve(), args.base)
        print(f"{'FAIL' if findings else 'pass'}  {name}")
        for f in findings:
            print(f"      {f}")
        failed = failed or bool(findings)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
