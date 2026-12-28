#!/usr/bin/env python3
"""Generate and judge every mutant of a unit's spec, and fail unless each one is killed or proven equivalent.

    python3 scripts/run_mutants.py --unit machine

The mutants are:

- the mechanical mutants of scripts/mutate_spec.py, regenerated on every run
  into mutants/<unit>/generated/ (gitignored), and
- the mutants that agents wrote, committed as mutants/<unit>/<name>.rs.

Each is judged with scripts/judge_mutant.py at its distinguishing input. A
judgment that says "killed" is itself a Verus proof that a statement rejects
the mutant's output, so nothing is archived: the next run judges again.

A mechanical mutant with no distinguishing input counts only if
core/src/<unit>/complete.rs proves it equivalent: it holds a copy named
mutant_<name>, where <name> is the mutant's name, and a proof
<name>_is_equivalent. Recursive calls in the copy call mutant_<name> too. The copy must match the
mutant that this run generates (comments and spacing aside), so a stale copy
cannot stand in for a changed mutant.

--part K/N judges only part K of N of the mutants, and writes only those
(proposal 0018).

Exit code 0 when every mutant is killed or proven equivalent; 1 otherwise.
"""

import argparse
import json
import re
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "stage0")]  # in a project, everything is in HERE
import judge_mutant  # noqa: E402
import mutate_spec  # noqa: E402
import rust_shapes  # noqa: E402
from lib import part_numbers, part_of, project_of  # noqa: E402

ROOT = project_of(__file__)


def norm(code):
    code = re.sub(r"//[^\n]*", "", code)
    return re.sub(r"\s+", "", code)


def proven_equivalents(repo, unit, work):
    """Names of mechanical mutants that complete.rs proves equivalent, with a copy that matches this run's mutant."""
    path = repo / "core" / "src" / unit / "complete.rs"
    text = path.read_text() if path.exists() else ""
    proven, findings = set(), []
    for name in re.findall(r"proof\s+fn\s+(\w+)_is_equivalent\s*\(", text):
        m = re.search(rf"pub\s+open\s+spec\s+fn\s+mutant_{name}\s*\(", text)
        if name not in work or not m:
            findings.append(f"complete.rs: {name} is not a mechanical mutant of this spec")
            continue
        target = work[name][4]
        start, end = mutate_spec.fn_span(text, f"mutant_{name}")
        # The copy is renamed to the generated mutant's name, so a recursive call in the copy must call the copy
        # itself, exactly as the generated mutant calls itself.
        copy = re.sub(rf"\bmutant_{name}\b", rust_shapes.mutant_of(target), text[start:end])
        generated = work[name][2]
        if norm(copy) != norm(generated):
            findings.append(f"complete.rs: the copy of {name} no longer matches the generated mutant")
            continue
        proven.add(name)
    return proven, findings


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--part", type=part_numbers, default=(1, 1))
    ap.add_argument("--json", type=Path, help="also write every verdict to this file")
    a = ap.parse_args()
    repo = Path(a.repo).resolve()
    spec = (repo / "core" / "src" / a.unit / "spec.rs").read_text()
    work = mutate_spec.mechanical_mutants(spec)
    out = repo / "mutants" / a.unit / "generated"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    agent = sorted((repo / "mutants" / a.unit).glob("*.rs"))

    def judge_agent(path):
        r = judge_mutant.judge(repo, a.unit, path)
        return {"mutant": r["mutant"], "source": "agent", "verdict": r["verdict"], "killed_by": r.get("killed_by")}

    def judge_mechanical(item):
        name, (op, desc, src, arm, fn) = item
        r = mutate_spec.make(repo, a.unit, out, name, op, desc, src, arm, fn)
        r.update(source="mechanical", mutant=f"{a.unit}/{name}")
        return r

    with ThreadPoolExecutor(a.jobs) as pool:
        results = list(pool.map(judge_agent, part_of(agent, a.part)))
        results += pool.map(judge_mechanical, part_of(list(work.items()), a.part))
    proven, findings = proven_equivalents(repo, a.unit, work)
    for r in results:
        if r["verdict"] == "equivalent on the candidates" and r["mutant"].split("/")[-1] in proven:
            r["verdict"] = "proven equivalent"
    counts = {}
    for r in results:
        counts[r["verdict"]] = counts.get(r["verdict"], 0) + 1
        if r["verdict"] not in ("killed", "proven equivalent"):
            findings.append(f"{r['mutant']} ({r['source']}): {r['verdict']}")
    for verdict, n in sorted(counts.items()):
        print(f"{n:4}  {verdict}")
    for f in findings:
        print(f"FAIL  {f}")
    if a.json:
        a.json.write_text(json.dumps(results, indent=2) + "\n")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
