"""Join the merged chunks into one source-coverage matrix.

    python3 scripts/join_chunks.py OUT CHUNK.toml...

Renumbers the rows R-0001, R-0002 … in chunk order, rewrites every reference
to a chunk-local id (C1-021) in the text fields to the new id, and writes the
header lines that stage 0 requires. It changes no disposition.
"""

import re
import sys
import tomllib

COMMIT = "7836f0ca3d4d955d48b8042a19309c182eb93c96"
LOCAL = re.compile(r"\bC\d+-\d{3}\b")
ORDER = ["id", "section", "rule", "sources", "disposition", "unit", "validator", "reason", "question", "default",
         "resolution", "note"]


def q(v):
    if isinstance(v, list):
        return "[" + ", ".join(q(x) for x in v) + "]"
    return '"' + str(v).replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ") + '"'


def main():
    out, paths = sys.argv[1], sys.argv[2:]
    rows, rejected = [], []
    for p in paths:
        d = tomllib.loads(open(p).read())
        rows += d.get("row", [])
        rejected += d.get("rejected", [])
    new = {r["id"]: f"R-{i:04d}" for i, r in enumerate(rows, 1)}
    fix = lambda s: LOCAL.sub(lambda m: new.get(m.group(0), m.group(0)), s) if isinstance(s, str) else s
    lines = [f"# pdd-method-commit: {COMMIT}", "# pdd-stale: false",
             "# The source-coverage matrix of pdd: one row per rule of docs/method.md (proposal 0001).", ""]
    for r in rows:
        r = {k: fix(v) for k, v in r.items()}
        r["id"] = new[r["id"]] if r["id"] in new else r["id"]
        lines.append("[[row]]")
        lines += [f"{k} = {q(r[k])}" for k in ORDER if k in r]
        lines += [f"{k} = {q(v)}" for k, v in r.items() if k not in ORDER]
        lines.append("")
    for rj in rejected:
        lines += ["[[rejected]]", f"ids = {q(rj['ids'])}", f"reason = {q(fix(rj['reason']))}", ""]
    open(out, "w").write("\n".join(lines))
    dangling = sorted({m for r in rows for v in r.values() if isinstance(v, str) for m in LOCAL.findall(v)} - set(new))
    print(f"{len(rows)} rows, {len(rejected)} rejections; dangling references: {dangling or 'none'}")


if __name__ == "__main__":
    main()
