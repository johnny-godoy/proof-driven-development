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

These table operators are for unit 1, whose spec defines OpState. Any other
unit gets the sequence operators instead, applied only to the code of exec
functions (not to proof blocks, specs or contracts):

    negate-test   a == b / a != b in a condition -> the other comparison
    start-index   let mut i: usize = N -> N + 1, and N - 1 when N > 0
    step          i = i + 1         ->  i = i + 2
    neighbour     v[i - 1]          ->  v[i]
    early-exit    return true / return false -> the other value
    empty-test    x.len() == 0 / x.len() != 0 -> the other comparison
    field-dropped Struct { f: f }   ->  f: Vec::new()
    branch-swap   if c { A } else { B } on one line -> if c { B } else { A }
    arm-value     => true, / => false,  ->  the other value
    arm-test      => a == b / => a != b ->  the other comparison
    bound-test    if a < b / if a > b ->  <= / >=
    unit-variant  E::A              ->  E::B, for each other variant B without fields of the spec's enum
                                        E, outside match patterns
    next-number   f: n + 1          ->  f: n
    first-number  f: 0              ->  f: 1
    variant       E::A { f: ... }   ->  E::B { f: ... }, for each other variant B of the spec's enum E
                                        with the same field names, outside match patterns
    and-or        a && b            ->  a || b, outside the conditions of loops
    or-and        a || b            ->  a && b, outside the conditions of loops
    value-test    a == b, a != b, a <= b, a < b or a > b in a value, not in the condition of `if` or `while`
                                    ->  the other comparison, or the bound moved by one
    add-step      i += 1            ->  i += 2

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

--part K/N makes only part K of N of the mutants (proposal 0018). A name does
not depend on the part, so two parts never write the same file.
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

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "stage0")]  # in a project, everything is in HERE
from lib import part_numbers, part_of, project_of, run_verus  # noqa: E402

ROOT = project_of(__file__)


STATEMENTS = set()  # filled in main
ENUMS = {}  # the variants with fields of each enum of the unit's spec that has one; filled in main
UNIT_VARIANTS = {}  # the variants without fields of each enum of the unit's spec; filled in main
FIELDS = {}  # (enum, variant) -> the field names of the variant, so a swap keeps valid Rust; filled in main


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


def exec_ranges(text):
    """(start, end) of the code of each exec function body, with its proof blocks cut out."""
    ranges = []
    for m in re.finditer(r"^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+\w+\s*\(", text, re.M):
        head = text[m.end():]
        brace = m.end() + head.index("\n{") + 1
        end = closing(text, brace)
        cuts = [(brace + p.start(), closing(text, brace + p.end() - 1))
                for p in re.finditer(r"\bproof\s*\{", text[brace:end])]
        pos = brace
        for a, b in cuts:
            ranges.append((pos, a))
            pos = b
        ranges.append((pos, end))
    return ranges


def closing(text, i):
    depth = 0
    for j in range(i, len(text)):
        depth += {"{": 1, "}": -1}.get(text[j], 0)
        if depth == 0:
            return j + 1
    raise SystemExit("unbalanced braces")


def sequence_sites(text):
    ranges = exec_ranges(text)

    def inside(pos):
        return any(a <= pos < b for a, b in ranges)
    found = []
    for m in re.finditer(r"\b(if|while) ([^{\n]*?) (==|!=) ", text):
        other = "!=" if m.group(3) == "==" else "=="
        start = m.start(3)
        if not (re.search(r"\.len\(\)$", m.group(2)) and text[m.end():m.end() + 1] == "0"):
            found.append(("negate-test", start, start + 2, other))
    for m in re.finditer(r"let mut (\w+): usize = (\d+);", text):
        n = int(m.group(2))
        found.append(("start-index", m.start(2), m.end(2), str(n + 1)))
        if n > 0:
            found.append(("start-index", m.start(2), m.end(2), str(n - 1)))
    for m in re.finditer(r"\b(\w+) = \1 \+ 1;", text):
        found.append(("step", m.start(), m.end(), f"{m.group(1)} = {m.group(1)} + 2;"))
    for m in re.finditer(r"\[(\w+) - 1\]", text):
        found.append(("neighbour", m.start(), m.end(), f"[{m.group(1)}]"))
    for m in re.finditer(r"\breturn (true|false);", text):
        found.append(("early-exit", m.start(), m.end(), f"return {'false' if m.group(1) == 'true' else 'true'};"))
    for m in re.finditer(r"\.len\(\) (==|!=) 0\b", text):
        found.append(("empty-test", m.start(), m.end(), f".len() {'!=' if m.group(1) == '==' else '=='} 0"))
    for m in re.finditer(r"\b(\w+): \1\b", text):
        found.append(("field-dropped", m.start(), m.end(), f"{m.group(1)}: Vec::new()"))
    for m in re.finditer(r"if ([^{\n]+) \{ ([^{}\n]+) \} else \{ ([^{}\n]+) \}", text):
        found.append(("branch-swap", m.start(), m.end(), f"if {m.group(1)} {{ {m.group(3)} }} else {{ {m.group(2)} }}"))
    for m in re.finditer(r"=> (true|false),", text):
        found.append(("arm-value", m.start(1), m.end(1), "false" if m.group(1) == "true" else "true"))
    for m in re.finditer(r"=> (\w+) (==|!=) (\w+)", text):
        found.append(("arm-test", m.start(2), m.end(2), "!=" if m.group(2) == "==" else "=="))
    for m in re.finditer(r"\bif ([^{\n]*?) ([<>]) ", text):
        found.append(("bound-test", m.start(2), m.end(2), m.group(2) + "="))
    for m in re.finditer(r"\b(\w+)::(\w+)\b(?!\s*[{(:])", text):
        if not in_pattern(text, m.start()):
            for v in UNIT_VARIANTS.get(m.group(1), []):
                if v != m.group(2) and m.group(2) in UNIT_VARIANTS[m.group(1)]:
                    found.append(("unit-variant", m.start(2), m.end(2), v))
    for m in re.finditer(r"\b(\w+): ([\w.]+) \+ 1\b", text):
        found.append(("next-number", m.start(), m.end(), f"{m.group(1)}: {m.group(2)}"))
    for m in re.finditer(r"\b(\w+): 0\b", text):
        found.append(("first-number", m.start(), m.end(), f"{m.group(1)}: 1"))
    for m in re.finditer(r"\b(\w+)::(\w+) \{ (\w+): ", text):
        if not in_pattern(text, m.start()):
            for v in ENUMS.get(m.group(1), []):
                if v != m.group(2) and FIELDS.get((m.group(1), v)) == FIELDS.get((m.group(1), m.group(2))):
                    found.append(("variant", m.start(2), m.end(2), v))
    for m in re.finditer(r" (&&|\|\|) ", text):
        if not in_condition(text, m.start(), "while"):
            other = "||" if m.group(1) == "&&" else "&&"
            found.append(("and-or" if other == "||" else "or-and", m.start(1), m.end(1), other))
    for m in re.finditer(r" (<=|<|>) | (==|!=) (?!0\b)|(?<!\.len\(\)) (==|!=) 0\b", text):
        k = m.lastindex
        if not in_condition(text, m.start(), "if|while"):
            other = {"==": "!=", "!=": "==", "<=": "<", "<": "<=", ">": ">="}[m.group(k)]
            found.append(("value-test", m.start(k), m.end(k), other))
    for m in re.finditer(r"\b(\w+) \+= 1;", text):
        found.append(("add-step", m.start(), m.end(), f"{m.group(1)} += 2;"))
    contracts = [(m.start(), m.end()) for m in re.finditer(r"^\s+(?:invariant|decreases|ensures|requires)\b.*?\n\s*\{\n",
                                                           text, re.M | re.S)]
    ghost = contracts + [(m.start(), m.end()) for m in re.finditer(r"\b(?:assert\s*\(|let ghost ).*?;\n", text, re.S)]
    seen = set()
    for op, i, j, repl in found:
        if inside(i) and not any(a <= i < b for a, b in ghost) and (i, j, repl) not in seen:
            seen.add((i, j, repl))
            yield op, i, j, repl


def in_condition(text, pos, keywords):
    """True when pos is in the condition of one of these keywords, on the same line."""
    line = text[text.rfind("\n", 0, pos) + 1:text.find("\n", pos)]
    return re.match(rf"\s*(?:\}} else )?(?:{keywords}) ", line) is not None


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


def patch_names(muts):
    """A name for each mutant that no other mutant of the file has."""
    names, used = [], set()
    for op, line, old, new, _ in muts:
        name = base = slug(f"{op} {old} to {new} line {line}")
        k = 2
        while name in used:
            name, k = f"{base}_{k}", k + 1
        used.add(name)
        names.append(name)
    return names


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("file", type=Path)
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--part", type=part_numbers, default=(1, 1))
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
    for name in re.findall(r"pub enum (\w+)", spec):
        found_enum = re.search(rf"pub enum {name}\s*\{{(.*?)\n\}}", spec, re.S)
        if not found_enum:
            continue  # a generic enum, or the words in a comment: no operator uses it
        body = found_enum.group(1)
        plain = re.findall(r"^\s*(\w+)\s*,", re.sub(r"//[^\n]*", "", body), re.M)
        if len(plain) > 1:
            UNIT_VARIANTS[name] = plain
        if re.search(rf"pub enum {name}\s*\{{[^}}]*\{{", spec):
            body = found_enum.group(1)
            clean = re.sub(r"//[^\n]*", "", body)
            ENUMS[name] = re.findall(r"^\s*(\w+)\s*\{", clean, re.M)
            for v, fields in re.findall(r"^\s*(\w+)\s*\{([^}]*)\}", clean, re.M):
                FIELDS[(name, v)] = tuple(re.findall(r"(\w+)\s*:(?!:)", fields))
    muts = []
    for op, i, j, repl in (sites(text, states, routes) if states else sequence_sites(text)):
        line = text[:i].count("\n") + 1
        muts.append((op, line, text[i:j], repl, text[:i] + repl + text[j:]))
    names = part_of(patch_names(muts), a.part)
    muts = part_of(muts, a.part)
    with ThreadPoolExecutor(a.jobs) as pool:
        statuses = list(pool.map(lambda m: run(repo, rel, m[4]), muts))
    out = a.out or repo / "mutants" / a.unit / "code"
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    complete = repo / "core" / "src" / a.unit / "complete.rs"
    determined = complete.exists() and re.search(r"proof\s+fn\s+statements_determine_spec\s*\(", complete.read_text())
    summary = []
    for name, (op, line, old, new, mutated), (status, log) in zip(names, muts, statuses):
        failed = failed_statements(log)
        entry = {"operator": op, "line": line, "from": old, "to": new, "status": status, "failed": failed}
        if status == "verify-fail" and failed:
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
