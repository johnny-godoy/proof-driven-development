"""Gate: no trusted construct in verified code unless trusted.toml lists it.

Scans core/**/*.rs and statements/**/*.rs after comments and string contents
are removed. It finds what Verus --no-cheating misses, and it repeats what
that flag catches, so the audit does not depend on one tool alone:

- every `verifier` or `verus` attribute outside SAFE_ATTRIBUTES (default deny:
  this catches external, external_body, truncate and rlimit);
- assume(, admit(, axiom fn, assume_specification, uninterp, unsafe;
- cfg and cfg_attr, which can hide code from the verifier;
- include!, macro_rules!, which can bring in code the audit does not see;
- any code outside the single verus! { } block of the file.

An entry in trusted.toml allows one finding: the same path, kind and
stripped line text. trusted.toml changes only through an accepted proposal.
"""

import re
import tomllib
from pathlib import Path

from lib import CORE, STATEMENTS, files_at, read, strip_rust

SAFE_ATTRIBUTES = {
    "opaque", "spinoff_prover", "loop_isolation", "nonlinear", "inline",
    "type_invariant", "when_used_as_spec", "accept_recursive_types", "reject_recursive_types",
}
ATTRIBUTE = re.compile(r"#\s*!?\s*\[\s*(?:verifier|verus)\s*(?:::\s*(\w+)|\(\s*(\w+))")
TOKENS = [
    ("assume", re.compile(r"\bassume\s*\(")),
    ("admit", re.compile(r"\badmit\s*\(")),
    ("axiom", re.compile(r"\baxiom\s+fn\b")),
    ("assume_specification", re.compile(r"\bassume_specification\b")),
    ("uninterp", re.compile(r"\buninterp\b")),
    ("unsafe", re.compile(r"\bunsafe\b")),
    ("cfg", re.compile(r"#\s*!?\s*\[\s*cfg(_attr)?\b")),
    ("include", re.compile(r"\binclude(_str|_bytes)?\s*!")),
    ("macro_rules", re.compile(r"\bmacro_rules\s*!")),
]
# Lines allowed outside the verus! block: imports, module declarations,
# #[path] attributes and lint settings.
OUTSIDE_OK = re.compile(
    r"^\s*(?:(?:pub\s+)?use\s[^;]*;|(?:pub\s+)?mod\s+\w+\s*;|#\[path\s*=\s*\"[^\"]*\"\]|#!?\[allow\([\w\s,:]*\)\])?\s*$"
)


def verus_block(code):
    """Return (start, end) of the one verus! { } block, or None."""
    starts = [m for m in re.finditer(r"\bverus!\s*\{", code)]
    if len(starts) != 1:
        return None
    depth, i = 0, starts[0].end() - 1
    for j in range(i, len(code)):
        depth += {"{": 1, "}": -1}.get(code[j], 0)
        if depth == 0:
            return starts[0].start(), j + 1
    return None


def findings_in(path, text):
    code = strip_rust(text)
    found = []
    lines = code.splitlines()
    for no, line in enumerate(lines, 1):
        for m in ATTRIBUTE.finditer(line):
            name = m.group(1) or m.group(2)
            if name not in SAFE_ATTRIBUTES:
                found.append((path, f"verifier::{name}", line.strip(), no))
        for kind, rx in TOKENS:
            if rx.search(line):
                found.append((path, kind, line.strip(), no))
    block = verus_block(code)
    if block is None:
        found.append((path, "verus-block", "file must hold exactly one verus! { } block", 0))
    else:
        outside = code[: block[0]] + code[block[1] :]
        for line in outside.splitlines():
            if not OUTSIDE_OK.match(line):
                found.append((path, "outside-verus", line.strip(), 0))
    return found


def allowed(repo):
    p = Path(repo) / "trusted.toml"
    if not p.exists():
        return set()
    entries = tomllib.loads(p.read_text()).get("allow", [])
    return {(e["path"], e["kind"], e["line"]) for e in entries}


def check(repo, base):
    allow = allowed(repo)
    findings = []
    for path in files_at(repo, None, CORE, ".rs") + files_at(repo, None, STATEMENTS, ".rs"):
        for p, kind, line, no in findings_in(path, read(repo, path)):
            if (p, kind, line) not in allow:
                findings.append(f"{p}:{no}: {kind} not in trusted.toml: {line}")
    return findings
