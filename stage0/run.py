"""Run the stage 0 gates on a repository.

    python3 stage0/run.py [--repo PATH] [--base REV] [--gate NAME ...]
                          [--except NAME ...] [--part K/N] [--unit NAME ...]

--part judges only part K of N of the mutants, for the gate `mutants`
(proposal 0016). --unit counts only the mutants of these units, for the gate
`mutant-count` (proposal 0018).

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
import gate_reaches_users  # noqa: E402
import gate_shown  # noqa: E402
import gate_verify  # noqa: E402
from lib import part_numbers  # noqa: E402

# Cheap gates first, as the method orders gates by cost.
GATES = {
    "frozen": gate_frozen,
    "method-commit": gate_method_commit,
    "shown": gate_shown,
    "reaches-users": gate_reaches_users,
    "axioms": gate_axioms,
    "diff": gate_diff,
    "verify": gate_verify,
    "mutant-count": gate_mutant_count,
    "mutants": gate_mutants,
}


def run_gate(name, repo, base, part=None, units=None):
    """Return the findings of one gate; a crash becomes a finding."""
    try:
        options = {"mutants": {"part": part}, "mutant-count": {"units": units}}.get(name, {})
        return GATES[name].check(repo, base, **{k: v for k, v in options.items() if v})
    except Exception:
        return [f"{name}: gate crashed:\n{traceback.format_exc()}"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    ap.add_argument("--base", default=None)
    ap.add_argument("--gate", action="append", choices=sorted(GATES))
    ap.add_argument("--except", dest="without", action="append", default=[], choices=sorted(GATES))
    ap.add_argument("--part", type=part_numbers)
    ap.add_argument("--unit", action="append")
    args = ap.parse_args()
    names = [name for name in args.gate or GATES if name not in args.without]
    if not names or (args.part and "mutants" not in names):
        ap.error("no gate would run, or --part is given without the gate mutants")
    if args.unit and "mutant-count" not in names:
        ap.error("--unit is given without the gate mutant-count")
    failed = False
    for name in names:
        findings = run_gate(name, Path(args.repo).resolve(), args.base, args.part, args.unit)
        print(f"{'FAIL' if findings else 'pass'}  {name}")
        for f in findings:
            print(f"      {f}")
        failed = failed or bool(findings)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
