#!/usr/bin/env python3
"""Count how many rules of the method have a check (proposal 0012, "What is proved").

    python3 scripts/count_checked_rules.py             the counts
    python3 scripts/count_checked_rules.py --missing   also each rule with no check, or with a part of one

spec/coverage.toml says for each rule how it is to be checked. spec/checks.toml says which check exists now:

    [[check]]
    by = ["statements/machine/x.rs", "driver/tests/plan.rs::a_test", "stage0/controls/frozen/reject-deleted"]
    rules = ["R-0001"]
    partly = "What of these rules has no check yet."     # left out when the check covers the whole rule

A check is a frozen statement, a test of the driver, a control of a gate, or a control in scripts/test_loop.py or
stage0/try_template.py (the text after `::` is in the name of the control). A rule counts as proved when each of its checks is a frozen statement, and else as tested.
The proof is about the core: the driver that calls it is tested.

The script fails when a check does not exist, when a rule is not in the coverage matrix or is left out there, when a rule is
there twice, and when `by`, `rules` or `partly` is empty. A person or an agent wrote which check covers which rule. No program can tell
whether that is true, so read the number as an upper limit that a review can lower. A rule for a person has no check here.
"""

import argparse
import re
import sys
import tomllib
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FROZEN = re.compile(r"^// pdd-status: frozen$", re.M)


def why_not_there(repo, check):
    """Why this check does not count, or None."""
    name, _, part = check.partition("::")
    path = repo / name
    if name.startswith("statements/"):
        if part or not path.is_file():
            return "there is no such statement"
        return None if FROZEN.search(path.read_text()) else "the statement is not frozen"
    if name.startswith(("stage0/controls/", ".pdd/controls/")):
        return None if not part and path.is_dir() and any(path.iterdir()) else "there is no such control"
    if name.startswith(("driver/tests/", "driver/src/")) and name.endswith(".rs"):
        test = rf"#\[test\]\s*(?:#\[[^\]]*\]\s*)*fn {re.escape(part)}\("
        return None if part and path.is_file() and re.search(test, path.read_text()) else "there is no such test"
    if name in ("scripts/test_loop.py", "stage0/try_template.py"):
        return None if part and path.is_file() and part in path.read_text() else "there is no such control"
    return "it is no statement, test or control"


def read(repo):
    """The problems, and for each rule that a check can cover: (the row, "proved", "tested", "partly" or "none", what is missing)."""
    rows = {r["id"]: r for r in tomllib.loads((repo / "spec/coverage.toml").read_text())["row"]}
    checks = tomllib.loads((repo / "spec/checks.toml").read_text()).get("check", [])
    problems, found = [], {}
    for i, c in enumerate(checks, 1):
        name = f"check {i} ({(c.get('by') or ['?'])[0]})"
        for field in {"by", "rules"} | (set(c) & {"partly"}):
            if not c.get(field) or isinstance(c[field], str) and not c[field].strip():
                problems.append(f"{name}: `{field}` is empty")
        problems += [f"{name}: the field '{f}' is not known" for f in sorted(set(c) - {"by", "rules", "partly"})]
        by = c.get("by", [])
        problems += [f"{b}: {why}" for b in by if (why := why_not_there(repo, b))]
        state = "partly" if "partly" in c else "proved" if all(b.startswith("statements/") for b in by) else "tested"
        for rule in c.get("rules", []):
            if rule not in rows:
                problems.append(f"{name}: {rule} is not in spec/coverage.toml")
            elif rows[rule]["disposition"] == "Excluded":
                problems.append(f"{name}: {rule} is left out in spec/coverage.toml")
            elif for_a_person(rows[rule]):
                problems.append(f"{name}: {rule} is for a person, so no program checks it")
            elif rule in found:
                problems.append(f"{name}: {rule} has a check already")
            found[rule] = (state, c.get("partly", ""))
    result = [(r, *found.get(i, ("none", ""))) for i, r in rows.items() if r["disposition"] != "Excluded"]
    return problems, result


def for_a_person(row):
    return row.get("validator", "").startswith("human:")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--repo", type=Path, default=ROOT)
    args.add_argument("--missing", action="store_true")
    args = args.parse_args()
    problems, rules = read(args.repo)
    for p in problems:
        print(f"FAIL  {p}")
    if problems:
        return 1
    people = sum(for_a_person(r) for r, _, _ in rules)
    rules = [x for x in rules if not for_a_person(x[0])]
    if args.missing:
        for row, state, what in rules:
            if state in ("partly", "none"):
                print(f"{state:6}  {row['id']}  {row['section']}: {row['rule']}" + (f"  [missing: {what}]" if what else ""))
    count = Counter(state for _, state, _ in rules)
    whole = count["proved"] + count["tested"]
    print(f"{len(rules)} rules need a check by a program. {whole} have one ({100 * whole / len(rules):.0f}%): "
          f"{count['proved']} proved, {count['tested']} tested.")
    print(f"{count['partly']} more have a check for a part ({100 * count['partly'] / len(rules):.0f}%). {count['none']} have none.")
    print(f"{people} other rules are for a person. No program checks them, so this does not count them.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
