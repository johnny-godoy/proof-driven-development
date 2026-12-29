"""Check the source-coverage matrix against the two extractions.

    python3 scripts/check_coverage.py spec/coverage.toml extractions/a.toml extractions/b.toml

The method's source-coverage gate fails when a normative statement has no
disposition, and until every difference between the two extractions is
resolved. So this check fails when:

- an extraction entry is in no row and no rejection, or in more than one;
- a row has no disposition, or lacks the field its disposition needs;
- a row comes from one extraction only and has no `resolution` saying why the
  other extraction has no entry for it;
- a rejection has no reason;
- an Excluded row has no `approved` field naming the owner's decision record,
  because the method requires the owner to approve each exclusion.

It then prints the counts per disposition and how many rows both extractions
found. Agreement shows that both found the same rules, not that they found all.
"""

import re
import sys
import tomllib
from collections import Counter

NEEDS = {
    "Formalized": "unit",            # the unit whose statements will cover it
    "External validator": "validator",
    "Excluded": "reason",            # the owner approves each exclusion
    "Ambiguous": "question",         # it goes to the owner's questionnaire
}
HEADER = re.compile(r"^#\s*pdd-([a-z0-9-]+):\s*(.*?)\s*$")


def ids_of(path):
    return [r["id"] for r in tomllib.loads(open(path).read()).get("rule", [])]


def check(matrix_path, extraction_paths):
    text = open(matrix_path).read()
    head = {m.group(1): m.group(2) for m in map(HEADER.match, text.splitlines()[:10]) if m}
    data = tomllib.loads(text)
    rows, rejected = data.get("row", []), data.get("rejected", [])
    findings = [f"header pdd-{f} is missing" for f in ("method-commit", "stale") if f not in head]
    known = {i: p for p in extraction_paths for i in ids_of(p)}
    letters = {i.split("-")[0] for i in known}
    used = Counter()
    for r in rows:
        rid = r.get("id", "?")
        used.update(r.get("sources", []))
        disp = r.get("disposition")
        if disp not in NEEDS:
            findings.append(f"{rid}: disposition {disp!r} is not one of {sorted(NEEDS)}")
        elif not r.get(NEEDS[disp]):
            findings.append(f"{rid}: a {disp} row needs `{NEEDS[disp]}`")
        elif disp == "Excluded" and not r.get("approved"):
            findings.append(f"{rid}: an Excluded row needs `approved`, the owner's decision record")
        found_by = {s.split("-")[0] for s in r.get("sources", [])}
        if not found_by:
            findings.append(f"{rid}: no sources")
        elif found_by != letters and not r.get("resolution"):
            findings.append(f"{rid}: found by {sorted(found_by)} only; add a `resolution`")
    for rj in rejected:
        used.update(rj.get("ids", []))
        if not rj.get("reason"):
            findings.append(f"rejection of {rj.get('ids')}: no reason")
    for i in known:
        if used[i] == 0:
            findings.append(f"{i}: in no row and no rejection")
        elif used[i] > 1:
            findings.append(f"{i}: used {used[i]} times")
    for i in used:
        if i not in known:
            findings.append(f"{i}: not an id of any extraction")
    return findings, rows, rejected, letters


def main():
    findings, rows, rejected, letters = check(sys.argv[1], sys.argv[2:])
    for f in findings:
        print(f"      {f}")
    both = sum(1 for r in rows if {s.split("-")[0] for s in r.get("sources", [])} == letters)
    print(f"rows: {len(rows)}; found by both extractions: {both}; rejections: {len(rejected)}")
    for disp, n in sorted(Counter(r.get("disposition") for r in rows).items(), key=lambda x: str(x[0])):
        print(f"  {disp}: {n}")
    print(f"{'FAIL' if findings else 'pass'}: {len(findings)} findings")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
