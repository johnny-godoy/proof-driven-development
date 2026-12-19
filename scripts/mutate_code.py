#!/usr/bin/env python3
"""Make one-site mutants of an exec file in core/ as patches, and keep those that the statements reject.

    python3 scripts/mutate_code.py core/src/machine/step.rs --out mutants/machine/code

Operators, each on one site of the file:

    state       OpState::S        ->  each other state (outside match patterns)
    action      Action::A         ->  Action::Rejected (unit variants outside patterns)
    route       RouteTarget::R    ->  the other route target
    guard       if f.x =>         ->  if !f.x =>
    bound       > 0 / < 255       ->  > 1 / < 254
    count       op.blocks + 1     ->  op.blocks

For each mutant the script applies the change to a copy of the repository and
runs the pinned Verus with --no-cheating, as stage 0's mutant gate does. A
mutant that fails a statement's postcondition `<name>(...)` is written as
mutants/<unit>/code/<name>.patch (gitignored), where <name> says what changed,
with the header lines that the gate reads. A mutant that verifies is a
survivor: the statements allow it. It is reported, not archived, because the
gate would reject it, and the exit code is 1, unless
core/src/<unit>/complete.rs proves that the statements determine the spec:
then a mutant that meets every statement equals the spec, and so the
original, and it is reported as equivalent. A mutant that fails only a
helper's own contract, or does not compile, is not kept; the counts of each
kind go to stderr.
"""

import argparse
import difflib
import json
import re
import shutil
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "stage0"))
from lib import run_verus  # noqa: E402


STATEMENTS = set()  # filled in main


def slug(text):
    text = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", text)
    return re.sub(r"_+", "_", re.sub(r"[^a-z0-9]+", "_", text.lower())).strip("_")


def in_pattern(text, pos):
    """True when pos is on the left of `=>` in a match arm line."""
    line_end = text.find("\n", pos)
    rest = text[pos:line_end]
    return "=>" in rest


def sites(text, states, routes):
    for m in re.finditer(r"OpState::(\w+)", text):
        if in_pattern(text, m.start()):
            continue
        for s in states:
            if s != m.group(1):
                yield "state", m.start(), m.end(), f"OpState::{s}"
    for m in re.finditer(r"Action::(\w+)(?=\s*[,}\n])", text):
        if m.group(1) != "Rejected" and not in_pattern(text, m.start()):
            yield "action", m.start(), m.end(), "Action::Rejected"
    for m in re.finditer(r"RouteTarget::(\w+)", text):
        for r in routes:
            if r != m.group(1):
                yield "route", m.start(), m.end(), f"RouteTarget::{r}"
    for m in re.finditer(r"if f\.(\w+) =>", text):
        yield "guard", m.start(), m.end(), f"if !f.{m.group(1)} =>"
    for m in re.finditer(r"> 0\b", text):
        yield "bound", m.start(), m.end(), "> 1"
    for m in re.finditer(r"< 255\b", text):
        yield "bound", m.start(), m.end(), "< 254"
    for m in re.finditer(r"op\.blocks \+ 1", text):
        yield "count", m.start(), m.end(), "op.blocks"


def failed_statements(log):
    """The statements whose postcondition Verus reports as failed: a statement name called in a quoted source line."""
    quoted = "\n".join(line for line in log.splitlines() if re.match(r"^\s*\d*\s*\|", line))
    return sorted(n for n in STATEMENTS if re.search(rf"\b{n}\s*\(", quoted))


def enum_variants(spec, name):
    m = re.search(rf"pub enum {name}\s*\{{(.*?)\n\}}", spec, re.S)
    if not m:
        return []
    body = re.sub(r"//[^\n]*", "", m.group(1))
    return re.findall(r"^\s*(\w+)\s*(?:\{[^}]*\})?\s*,", body, re.M)


def run(repo, rel, mutated):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "tree"
        shutil.copytree(repo, work, ignore=shutil.ignore_patterns(".git", "__pycache__"))
        (work / rel).write_text(mutated)
        return run_verus(work)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("file", type=Path)
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--jobs", type=int, default=4)
    a = ap.parse_args()
    repo = Path(a.repo)
    target = a.file if a.file.is_absolute() else repo / a.file
    rel = target.resolve().relative_to(repo.resolve()).as_posix()
    if not rel.startswith("core/"):
        raise SystemExit("the file must be under core/")
    text = (repo / rel).read_text()
    spec = (repo / "core" / "src" / a.unit / "spec.rs").read_text()
    states, routes = enum_variants(spec, "OpState"), enum_variants(spec, "RouteTarget")
    STATEMENTS.update(p.stem for p in (repo / "statements" / a.unit).glob("*.rs"))
    muts = []
    for op, i, j, repl in sites(text, states, routes):
        line = text[:i].count("\n") + 1
        muts.append((op, line, text[i:j], repl, text[:i] + repl + text[j:]))
    with ThreadPoolExecutor(a.jobs) as pool:
        statuses = list(pool.map(lambda m: run(repo, rel, m[4]), muts))
    out = a.out or repo / "mutants" / a.unit / "code"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    complete = repo / "core" / "src" / a.unit / "complete.rs"
    determined = complete.exists() and re.search(r"proof\s+fn\s+statements_determine_spec\s*\(", complete.read_text())
    summary, used = [], set()
    for (op, line, old, new, mutated), (status, log) in zip(muts, statuses):
        failed = failed_statements(log)
        entry = {"operator": op, "line": line, "from": old, "to": new, "status": status, "failed": failed}
        if status == "verify-fail" and failed:
            name = base = slug(f"{op} {old} to {new} line {line}")
            k = 2
            while name in used:
                name, k = f"{base}_{k}", k + 1
            used.add(name)
            diff = "".join(difflib.unified_diff(text.splitlines(True), mutated.splitlines(True),
                                                f"a/{rel}", f"b/{rel}"))
            (out / f"{name}.patch").write_text(
                f"# pdd-mutant: {a.unit}/code/{name}\n"
                f"# pdd-statement: statements/{a.unit}/{failed[0]}.rs\n"
                f"# pdd-input: {op} at {rel} line {line}: {old} -> {new}; the verifier finds the input\n"
                + diff)
            entry["patch"] = f"{name}.patch"
        summary.append(entry)
    print(json.dumps(summary, indent=2))
    counts = {}
    for e in summary:
        kind = ("rejected by a statement" if e.get("patch") else
                "equivalent: verifies, and the statements determine the spec" if e["status"] == "pass" and determined else
                "survivor (verifies)" if e["status"] == "pass" else
                "fails only a helper contract" if e["status"] == "verify-fail" else
                f"does not reach verification ({e['status']})")
        counts[kind] = counts.get(kind, 0) + 1
    for kind, n in counts.items():
        print(f"{n:4}  {kind}", file=sys.stderr)
    return 0 if counts.get("survivor (verifies)", 0) == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
