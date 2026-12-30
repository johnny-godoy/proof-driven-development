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
- has a proof <name>_holds that does not ensure <name>(<params>, spec_<fn>(<params>)),
  where spec_<fn> is a function under mutation of the spec (any `pub open spec
  fn spec_<fn>` in spec.rs); this proof says which function the statement is about;
- is not included by core/src/statements.rs, the hand-kept list that wires the
  statements into the crate.

With --implementation PATH FN, it also checks that the exec function FN
ensures <name>(...) for every statement about spec_FN, so a new statement
cannot be left out of the code's contract. Give --implementation once for each
exec function; a statement about a function that no --implementation names is
a finding.

With --wire, it rewrites core/src/statements.rs from the statement files of
every unit and
adds `pub mod statements;` to core/src/lib.rs when it is not there. The file
is committed, because the crate does not compile without it.

Exit code 0 when there are no findings.
"""

import argparse
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "stage0")]  # in a project, everything is in HERE
from lib import header, project_of, strip_rust  # noqa: E402
import rust_shapes  # noqa: E402

ROOT = project_of(__file__)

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
    spec_text = strip_rust(spec.read_text()) if spec.exists() else ""
    spec_fns = set(SPEC_FN_NAME.findall(spec_text))
    mutated = rust_shapes.spec_functions(spec_text)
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
        target, _ = rust_shapes.holds_target(code, name)
        if target is None or target not in mutated:
            findings.append(f"{rel}: `proof fn {name}_holds(...)` must ensure `{name}(<its parameters>, "
                            f"spec_<fn>(<its parameters>))` for a function of the spec: one of {mutated}")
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


def statement_targets(repo, unit):
    """{statement name: the spec function its proof is about}."""
    out = {}
    for p in sorted((Path(repo) / "statements" / unit).glob("*.rs")):
        out[p.stem] = rust_shapes.holds_target(strip_rust(p.read_text()), p.stem)[0]
    return out


def check_implementation(repo, unit, path, fn):
    """The exec function `fn` in `path` ensures <name>(...) for every statement about spec_<fn>."""
    repo = Path(repo)
    code = strip_rust((repo / path).read_text())
    m = re.search(rf"\bfn\s+{fn}\s*\(", code)
    if m:
        p_close = rust_shapes.closing(code, m.end() - 1)
        m = re.match(r"\s*->\s*\([^)]*\)\s*(?:requires\b.*?)?\bensures\b(.*?)\n\{", code[p_close:], re.S)
    if not m:
        return [f"{path}: no `fn {fn}(...) -> (r: ...) [requires ...] ensures ...`"]
    names = {n for n, t in statement_targets(repo, unit).items() if t == f"spec_{fn}"}
    return [f"{path}: `{fn}` does not ensure {n}" for n in sorted(names)
            if not re.search(rf"\b{n}\s*\(", m.group(1))]


def check_implementations(repo, unit, pairs):
    """Each pair (path, fn) passes check_implementation, and every statement's function has an implementation."""
    findings = []
    for path, fn in pairs:
        findings += check_implementation(repo, unit, path, fn)
    named = {f"spec_{fn}" for _, fn in pairs}
    for n, t in statement_targets(repo, unit).items():
        if t and t not in named:
            findings.append(f"statements/{unit}/{n}.rs: is about {t}, but no --implementation names `{t[5:]}`")
    return findings


def wire(repo, unit=None):
    """Rewrite core/src/statements.rs from the statements of every unit (`unit` is kept for old callers)."""
    repo = Path(repo)
    files = sorted((repo / "statements").glob("*/*.rs"))
    lines = ["use vstd::prelude::*;", ""]
    for path in files:
        u = path.parent.name
        lines += [f'#[path = "../../statements/{u}/{path.name}"]', f"pub mod {path.stem};",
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
    ap.add_argument("--implementation", nargs=2, metavar=("PATH", "FN"), action="append",
                    help="also check that exec function FN in PATH ensures every statement about spec_FN; "
                         "give once per exec function")
    a = ap.parse_args()
    findings = check(a.repo, a.unit)
    if a.implementation:
        findings += check_implementations(a.repo, a.unit, a.implementation)
    for f in findings:
        print(f"FAIL  {f}")
    if a.wire:
        wire(a.repo, a.unit)
        findings = [f for f in findings if not f.startswith("core/src/statements.rs:")]
    print("pass" if not findings else f"{len(findings)} findings")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
