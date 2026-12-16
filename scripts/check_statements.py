#!/usr/bin/env python3
"""Check the shape of a unit's statements, and wire them into the crate.

Each statement is statements/<unit>/sNN.rs. The check rejects a statement
that:

- lacks a header line pdd-status, pdd-method-commit, pdd-stale, pdd-source
  or pdd-claim;
- does not define `pub open spec fn sNN(` (the predicate named after the
  file) and `proof fn sNN_holds(`;
- uses `forall` or `exists` in the predicate, because the mutant judge must
  evaluate the predicate at one concrete input;
- calls a function of the unit's spec (spec.rs) in the predicate, because a
  statement that restates the spec cannot catch the spec's own errors.

With --wire, it writes core/src/statements.rs, which includes every
statement file by #[path], and adds `pub mod statements;` to the verus!
block of core/src/lib.rs when it is not there. Wiring needs no judgment, so
the driver does it, not an agent.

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
STATEMENT_NAME = re.compile(r"^s\d\d$")
MAX_STATEMENTS = 10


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
            findings.append(f"{rel}: a statement file is named sNN.rs")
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
        if not re.search(rf"\bproof\s+fn\s+{name}_holds\s*\(", code):
            findings.append(f"{rel}: no `proof fn {name}_holds(`")
        if re.search(r"\b(forall|exists)\b", body):
            findings.append(f"{rel}: the predicate uses a quantifier; the judge cannot evaluate it at one input")
        for fn in sorted(spec_fns):
            if re.search(rf"\b{fn}\s*\(", body):
                findings.append(f"{rel}: the predicate calls `{fn}` of the spec; state the property directly")
    return findings


def wire(repo, unit):
    repo = Path(repo)
    files = sorted((repo / "statements" / unit).glob("s*.rs"))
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
    a = ap.parse_args()
    findings = check(a.repo, a.unit)
    for f in findings:
        print(f"FAIL  {f}")
    if a.wire and not findings:
        wire(a.repo, a.unit)
    print("pass" if not findings else f"{len(findings)} findings")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
