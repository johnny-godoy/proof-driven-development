"""Check one rule extraction of the method. Standard library only.

    python3 scripts/check_extraction.py extractions/a.toml

Checks the header, the fields and vocabulary of each entry, that ids are unique
and in order, and that each quote is a piece of one line of the method at the
commit that the header names. It does not check that a quote supports its
rule, or that the extraction is complete: an agent or a human judges those.
"""

import re
import sys
import tomllib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "stage0"))

from lib import method_text  # noqa: E402

ACTORS = {"driver", "plugin", "gate", "ci", "orchestrator", "human:owner", "human:auditor", "project", "report"}
STRENGTHS = {"must", "must-not", "should", "should-not", "may", "defines"}
FIELDS = {"id", "section", "quote", "rule", "actor", "strength"}
HEADER = re.compile(r"^#\s*pdd-([a-z0-9-]+):\s*(.*?)\s*$")


def norm(s):
    return " ".join(s.split())


def method_lines(commit):
    return [norm(line) for line in method_text(".", commit).splitlines()]


def line_of(quote, lines):
    """1-based number of the first line that holds the quote, or 0."""
    q = norm(quote)
    return next((i for i, line in enumerate(lines, 1) if q and q in line), 0)


def load(path):
    text = open(path).read()
    head = {m.group(1): m.group(2) for m in map(HEADER.match, text.splitlines()[:10]) if m}
    return head, tomllib.loads(text).get("rule", [])


def check(path):
    head, rules = load(path)
    findings = []
    for field in ("method-commit", "stale", "extraction", "position"):
        if field not in head:
            findings.append(f"header pdd-{field} is missing")
    if findings:
        return findings, rules
    letter, lines = head["extraction"], method_lines(head["method-commit"])
    for n, r in enumerate(rules, 1):
        rid = r.get("id", f"#{n}")
        missing = FIELDS - r.keys()
        if missing:
            findings.append(f"{rid}: missing {sorted(missing)}")
            continue
        if r["id"] != f"{letter}-{n:03d}":
            findings.append(f"{rid}: expected id {letter}-{n:03d}")
        if r["actor"] not in ACTORS and not r["actor"].startswith("agent:"):
            findings.append(f"{rid}: unknown actor {r['actor']!r}")
        if r["strength"] not in STRENGTHS:
            findings.append(f"{rid}: unknown strength {r['strength']!r}")
        if not line_of(r["quote"], lines):
            findings.append(f"{rid}: quote not found in the method: {r['quote'][:80]!r}")
    return findings, rules


def main():
    failed = False
    for path in sys.argv[1:]:
        findings, rules = check(path)
        print(f"{'FAIL' if findings else 'pass'}  {path}: {len(rules)} entries, {len(findings)} findings")
        for f in findings:
            print(f"      {f}")
        failed = failed or bool(findings)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
