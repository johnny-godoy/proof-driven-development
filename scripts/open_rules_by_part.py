#!/usr/bin/env python3
"""Show how many rules of the method still need a check, for each part of the plan.

    python3 scripts/open_rules_by_part.py              the number of open rules for each part
    python3 scripts/open_rules_by_part.py STEP         also each open rule of this part

spec/open_rules.toml gives each open rule to one step of plan/steps.toml:

    [[part]]
    step = "isolation"
    rules = ["R-0231", "R-0232"]

A rule is open when count_checked_rules.py finds no check for it, or only a part of one. The script fails when an open rule has no part, when a
rule has two parts or does not exist, and when a part names no step of the plan or a step that is done while a rule is still open. An
agent chose the parts, and no program can tell whether a part really gives a rule its check.
"""

import argparse
import sys
import tomllib
from collections import Counter
from pathlib import Path

import count_checked_rules

ROOT = Path(__file__).resolve().parent.parent


def read(repo):
    """The problems, and for each step the open rules that it gives a check: {step: [(rule id, text, "partly" or "none")]}."""
    found, rules = count_checked_rules.read(repo)
    if found:
        return found, {}
    known = {row["id"] for row, _, _ in rules}
    still_open = {row["id"]: (row["rule"], state) for row, state, _ in rules
                  if state in ("partly", "none") and not count_checked_rules.for_a_person(row)}
    # A task or a unit is a part of the plan too, and it is never "done" here: its file goes away after its merge.
    steps = {s["id"]: s.get("state") for s in tomllib.loads((repo / "plan/steps.toml").read_text()).get("step", [])}
    steps |= {f.stem: None for folder in ("operations", "units") for f in (repo / "plan" / folder).glob("*.toml")}
    problems, parts = [], {}
    listed = Counter()
    for part in tomllib.loads((repo / "spec/open_rules.toml").read_text()).get("part", []):
        step = part["step"]
        listed.update(part["rules"])
        parts[step] = [(r, *still_open[r]) for r in part["rules"] if r in still_open]
        if step not in steps:
            problems.append(f"{step} is no step of the plan")
        elif steps[step] == "done" and parts[step]:
            problems.append(f"{step} is done, but {len(parts[step])} of its rules are open, such as {parts[step][0][0]}")
    problems += [f"{r} has {n} parts" for r, n in listed.items() if n > 1]
    problems += [f"{r} is no rule that needs a check" for r in listed if r not in known]
    problems += [f"{r} is open and has no part: {text}" for r, (text, _) in still_open.items() if r not in listed]
    return problems, parts


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("step", nargs="?")
    step = args.parse_args().step
    problems, parts = read(ROOT)
    for p in problems:
        print(f"FAIL  {p}")
    if problems:
        return 1
    if step and step not in parts:
        print(f"FAIL  no part is called {step}")
        return 1
    for name, rules in sorted(parts.items(), key=lambda p: -len(p[1])):
        if step in (None, name):
            print(f"{len(rules):4}  {name}")
    for rule, text, state in parts.get(step, []):
        print(f"      {rule}  {state:6}  {text}")
    if not step:
        print(f"{sum(map(len, parts.values())):4}  open rules")
    return 0


if __name__ == "__main__":
    sys.exit(main())
