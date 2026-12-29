"""Group the entries of two extractions whose quotes overlap. Standard library only.

    python3 scripts/match_extractions.py extractions/a.toml extractions/b.toml > groups.json

Each quote is placed at its line and character span in docs/method.md. Two
entries whose spans on the same line overlap are linked, and each connected
group of links becomes one candidate row. This is a first cut for the merge,
not a decision: entries that state the same rule with quotes that do not
overlap end up in separate groups, and the person or agent who merges joins
them by judgment.
"""

import json
import sys

from check_extraction import load, method_lines, norm


def span(quote, lines):
    q = norm(quote)
    for i, line in enumerate(lines, 1):
        j = line.find(q)
        if q and j >= 0:
            return i, j, j + len(q)
    return 0, 0, 0


def main():
    entries = []
    for path in sys.argv[1:]:
        head, rules = load(path)
        lines = method_lines(head["method-commit"])
        for r in rules:
            line, a, b = span(r["quote"], lines)
            entries.append({**r, "line": line, "start": a, "end": b})
    parent = list(range(len(entries)))

    def find(i):
        while parent[i] != i:
            parent[i] = parent[parent[i]]
            i = parent[i]
        return i

    for i, x in enumerate(entries):
        for j in range(i + 1, len(entries)):
            y = entries[j]
            if x["id"][0] != y["id"][0] and x["line"] == y["line"] and x["start"] < y["end"] and y["start"] < x["end"]:
                parent[find(i)] = find(j)
    groups = {}
    for i, e in enumerate(entries):
        groups.setdefault(find(i), []).append(e)
    out = sorted(groups.values(), key=lambda g: min(e["line"] for e in g))
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)
    sides = [{e["id"][0] for e in g} for g in out]
    print(f"\n{len(out)} groups; both sides: {sum(len(s) == 2 for s in sides)}", file=sys.stderr)


if __name__ == "__main__":
    main()
