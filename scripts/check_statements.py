#!/usr/bin/env python3
"""Check the shape of a unit's statements, and wire them into the crate.

Each statement is statements/<unit>/<name>.rs, where <name> says in snake
case what the statement checks. The check rejects a statement that:

- lacks a header line pdd-status, pdd-method-commit, pdd-stale, pdd-source
  or pdd-claim;
- does not define `pub open spec fn <name>(` (the predicate named after
  the file) and `proof fn <name>_holds(`;
- uses `forall` or `exists` in the predicate, because the mutant judge must
  evaluate the predicate at one concrete input;
- calls a function of the unit's spec (spec.rs) in the predicate, because a
  statement that restates the spec cannot catch the spec's own errors;
- defines any spec function other than <name> (a helper would escape the
  checks above);
- has a proof <name>_holds that does not ensure <name>(<params>, spec_step(<params>));
- is not included by core/src/statements.rs, the hand-kept list that wires the
  statements into the crate.

With --implementation PATH FN, it also checks that the exec function FN
ensures <name>(...) for every statement, so a new statement cannot be left out
of the code's contract.

With --wire, it rewrites core/src/statements.rs from the statement files and
adds `pub mod statements;` to core/src/lib.rs when it is not there. The file
is committed, because the crate does not compile without it.

Exit code 0 when there are no findings.
"""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "stage0"))
from lib import header, strip_rust  # noqa: E402

FIELDS = ("status", "method-commit", "stale", "source", "claim")
SPEC_FN_NAME = re.compile(r"\bspec\s+fn\s+([A-Za-z_][A-Za-z0-9_]*)")
STATEMENT_NAME = re.compile(r"^[a-z][a-z0-9_]*[a-z0-9]$")
MAX_STATEMENTS = 10


def norm(text):
    return re.sub(r"\s+", "", text)


def predicate_body(code, name):
    """The text of `pub open spec fn name(...) ... { body }`, or None."""
    m = re.search(rf"pub\s+open\s+spec\s+fn\s+{name}\s*\(", code)
    if not m:
        return None
    i = code.index("{", m.end())
    depth = 0
    for j in range(i, len(code)):
        depth += {"{": 1, "}": -1}.get(code[j], 0)
        if depth == 0:
            return code[m.start():j + 1]
    return None


def check(repo, unit):
    repo = Path(repo)
    findings = []
    spec = repo / "core" / "src" / unit / "spec.rs"
    spec_fns = set(SPEC_FN_NAME.findall(strip_rust(spec.read_text()))) if spec.exists() else set()
    files = sorted((repo / "statements" / unit).glob("*.rs"))
    if not files:
        return [f"statements/{unit}/: no statements"]
    if len(files) > MAX_STATEMENTS:
        findings.append(f"statements/{unit}/: {len(files)} statements; a unit has at most {MAX_STATEMENTS}")
    for path in files:
        rel = path.relative_to(repo)
        name = path.stem
        if not STATEMENT_NAME.match(name):
            findings.append(f"{rel}: a statement file is named in snake case after what it checks")
            continue
        text = path.read_text()
        h = header(text)
        for field in FIELDS:
            if not h.get(field):
                findings.append(f"{rel}: header pdd-{field} is missing")
        code = strip_rust(text)
        body = predicate_body(code, name)
        if body is None:
            findings.append(f"{rel}: no `pub open spec fn {name}(`")
            continue
        holds = re.search(rf"\bproof\s+fn\s+{name}_holds\s*\(([^)]*)\)\s*ensures\s+{name}\s*\(([^;{{]*)\)\s*,?\s*\{{", code)
        params = [x.split(":")[0].strip() for x in holds.group(1).split(",") if x.strip()] if holds else []
        args = ", ".join(params)
        if not holds or norm(holds.group(2)) != norm(f"{args}, spec_step({args})"):
            findings.append(f"{rel}: `proof fn {name}_holds(...)` must ensure `{name}(<its parameters>, spec_step(<its parameters>))`")
        others = [n for n in SPEC_FN_NAME.findall(code) if n != name]
        if others:
            findings.append(f"{rel}: a statement file defines one spec function, `{name}`; found {others}")
        if re.search(r"\b(forall|exists)\b", body):
            findings.append(f"{rel}: the predicate uses a quantifier; the judge cannot evaluate it at one input")
        for fn in sorted(spec_fns):
            if re.search(rf"\b{fn}\s*\(", body):
                findings.append(f"{rel}: the predicate calls `{fn}` of the spec; state the property directly")
    wiring = repo / "core" / "src" / "statements.rs"
    wired = wiring.read_text() if wiring.exists() else ""
    for path in files:
        if f'#[path = "../../statements/{unit}/{path.name}"]' not in wired:
            findings.append(f"core/src/statements.rs: does not include statements/{unit}/{path.name}")
    return findings


def check_implementation(repo, unit, path, fn):
    """The exec function `fn` in `path` ensures <name>(...) for every statement of the unit."""
    repo = Path(repo)
    code = strip_rust((repo / path).read_text())
    m = re.search(rf"\bfn\s+{fn}\s*\([^)]*\)\s*->\s*\([^)]*\)\s*ensures(.*?)\n\{{", code, re.S)
    if not m:
        return [f"{path}: no `fn {fn}(...) -> (r: ...) ensures ...`"]
    names = {p.stem for p in (repo / "statements" / unit).glob("*.rs")}
    return [f"{path}: `{fn}` does not ensure {n}" for n in sorted(names)
            if not re.search(rf"\b{n}\s*\(", m.group(1))]


def wire(repo, unit):
    repo = Path(repo)
    files = sorted((repo / "statements" / unit).glob("*.rs"))
    lines = ["use vstd::prelude::*;", ""]
    for path in files:
        lines += [f'#[path = "../../statements/{unit}/{path.name}"]', f"pub mod {path.stem};",
                  f"pub use {path.stem}::*;", ""]
    lines += ["verus! {", "} // verus!", ""]
    (repo / "core" / "src" / "statements.rs").write_text("\n".join(lines))
    lib = repo / "core" / "src" / "lib.rs"
    text = lib.read_text()
    if not re.search(r"^\s*pub mod statements;", text, re.M):
        text = re.sub(r"(verus!\s*\{\n)", r"\1\npub mod statements;\n", text, count=1)
        lib.write_text(text)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    ap.add_argument("--wire", action="store_true")
    ap.add_argument("--implementation", nargs=2, metavar=("PATH", "FN"),
                    help="also check that exec function FN in PATH ensures every statement")
    a = ap.parse_args()
    findings = check(a.repo, a.unit)
    if a.implementation:
        findings += check_implementation(a.repo, a.unit, *a.implementation)
    for f in findings:
        print(f"FAIL  {f}")
    if a.wire:
        wire(a.repo, a.unit)
        findings = [f for f in findings if not f.startswith("core/src/statements.rs:")]
    print("pass" if not findings else f"{len(findings)} findings")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
