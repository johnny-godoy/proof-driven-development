#!/usr/bin/env python3
"""Judge one mutant of a spec function at its distinguishing input.

A unit's spec (core/src/<unit>/spec.rs) has one or more functions under
mutation, each named spec_<name>. A mutant is a file mutants/<unit>/<id>.rs.
It holds header lines and one Verus spec function named mutant_<name> with the
same parameters and result type as spec_<name>; for unit 1:

    // pdd-mutant: machine/redo_refills_the_retry_budget
    // pdd-input: (Status::Gating, Event::GateFail, Counters { ... })
    // pdd-idea: a failed gate always returns to Ready

    pub open spec fn mutant_step(...) -> ... { ... }

pdd-input is a tuple of Rust expressions, one for each parameter of
spec_<name>. Each statement is a file statements/<unit>/<statement>.rs that defines
`pub open spec fn <statement>(<the parameters of spec_<name>>, out: <its result>) -> bool`
and a proof `<statement>_holds` that ensures it of spec_<name>; that proof says
which spec function the statement is about, and the judge asks only the
statements about the function that the mutant replaces.

The judge builds a copy of the repository, adds a module with the mutant and
one probe, and asks the pinned Verus (with --no-cheating) to evaluate one
closed expression by `assert(...) by (compute)`. Verus then answers "true"
(it verifies), "false" (it reports that the expression simplifies to false)
or neither, which the judge records as "unknown". The questions:

1. differs: mutant_<name>(input) != spec_<name>(input). If this is false, the
   mutant equals the spec at this input: verdict "not-different".
2. for each statement S about spec_<name>: S(input, mutant_<name>(input)). If this is false, S
   rejects the mutant's output at the input: verdict "killed by S" (the
   first such S, in file order). If it is true for every S: "survivor".

Anything else is "unknown". Only a refutation kills.

Exit code: 0 killed, 1 survivor, 2 unknown or not-different, 3 usage or setup
error.
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "stage0"))
from lib import header, run_verus, strip_rust  # noqa: E402

sys.path.insert(0, str(ROOT / "scripts"))
import rust_shapes  # noqa: E402
from rust_shapes import params, split_top as _split_top  # noqa: E402,F401

MUTANT_FN = re.compile(r"pub\s+open\s+spec\s+fn\s+mutant_\w+\s*\(")
SIMPLIFIES_TO_FALSE = re.compile(r"^error: expression simplifies to (?:false|`.*`, which evaluates to false)$")
STATEMENT_FN = r"pub\s+open\s+spec\s+fn\s+{name}\s*\("


def split_top(text):
    """Split on top-level commas; a usage error when the brackets do not balance."""
    try:
        return _split_top(text)
    except ValueError:
        raise SystemExit("pdd-input has unbalanced brackets")


def norm(text):
    return " ".join(text.split())


def mutant_body(text):
    """The mutant source after its header lines, from the first non-comment line."""
    lines = text.splitlines()
    i = 0
    while i < len(lines) and (not lines[i].strip() or lines[i].lstrip().startswith("//")):
        i += 1
    return "\n".join(lines[i:]).strip() + "\n"


ITEM = re.compile(r"^\s*(?:#\[|(?:pub(?:\([^)]*\))?\s+)?(?:open\s+|closed\s+)?(?:spec\s+|proof\s+|exec\s+)?"
                  r"(?:fn|struct|enum|const|static|mod|use|type|trait|impl|macro_rules!|broadcast|axiom|global)\b)", re.M)


def check_single_item(path, src):
    """A mutant file holds exactly one item, `mutant_<name>`, and nothing that could hide a spec or statement name."""
    items = ITEM.findall(strip_rust(src))
    if len(items) != 1 or len(MUTANT_FN.findall(src)) != 1:
        raise SystemExit(f"{path}: a mutant file holds exactly one item, `pub open spec fn mutant_<name>`; "
                         f"found {len(items)} items")
    depth = 0
    body = strip_rust(src)
    end = None
    for k, ch in enumerate(body):
        depth += {"{": 1, "}": -1}.get(ch, 0)
        if ch == "}" and depth == 0:
            end = k
            break
    if end is None or body[end + 1:].strip():
        raise SystemExit(f"{path}: text after the end of the mutant function")


def module_text(unit, mutant_src, probe, deps=()):
    return (
        "use vstd::prelude::*;\n"
        f"use crate::{unit}::spec::*;\n"
        + "".join(f"#[allow(unused_imports)]\nuse crate::{d}::spec::*;\n" for d in deps) +
        "#[allow(unused_imports)]\n"
        "use crate::statements::*;\n\n"
        "verus! {\n\n"
        f"{mutant_src}\n"
        f"{probe}\n"
        "} // verus!\n"
    )


def spec_deps(src, unit):
    """The other units whose spec the spec of `unit` uses (`crate::<unit>::`), and theirs in turn."""
    found, todo = [], [unit]
    while todo:
        spec = src / todo.pop() / "spec.rs"
        for d in re.findall(r"\bcrate::(\w+)::", spec.read_text() if spec.exists() else ""):
            if d not in found and d != unit and (src / d).is_dir():
                found.append(d)
                todo.append(d)
    return found


def keep_one_unit(work, unit):
    """Drop the other units from a copy of the crate: a judgment is about one unit and its statements only.

    A unit whose spec the unit's spec uses (unit 4 calls unit 1's step) stays, with its statements, because the
    unit does not compile without it."""
    src = work / "core" / "src"
    lib = src / "lib.rs"
    text = lib.read_text()
    keep = {unit, *spec_deps(src, unit)}
    for other in src.iterdir():
        if other.is_dir() and other.name not in keep:
            shutil.rmtree(other)
            text = re.sub(rf"^\s*pub mod {re.escape(other.name)};\n", "", text, flags=re.M)
    lib.write_text(text)
    wiring = src / "statements.rs"
    if wiring.exists():
        # Keep the wiring lines of this unit only, and every other line (the prelude and the verus! block).
        lines = wiring.read_text().splitlines(keepends=True)
        kept, k = [], 0
        while k < len(lines):
            m = re.match(r'#\[path = "\.\./\.\./statements/([^/]+)/', lines[k])
            if m:
                block = lines[k:k + 3]  # #[path], pub mod, pub use
                if m.group(1) in keep:
                    kept += block
                k += 3
                continue
            kept.append(lines[k])
            k += 1
        wiring.write_text("".join(kept))


def run_probe(repo, unit, mutant_src, probe):
    """Verify the unit plus a judge module. Returns run_verus's status."""
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "tree"
        shutil.copytree(repo, work, ignore=shutil.ignore_patterns(".git", "__pycache__", "mutants"))
        keep_one_unit(work, unit)
        mod = work / "core" / "src" / unit / "mod.rs"
        deps = spec_deps(work / "core" / "src", unit)
        (mod.parent / "judge.rs").write_text(module_text(unit, mutant_src, probe, deps))
        mod.write_text(mod.read_text() + "\npub mod judge;\n")
        status, out = run_verus(work)
    return status, out


def probe_line(mutant_src, probe, deps=()):
    """The line of the probe's assert in judge.rs, as module_text lays it out."""
    text = module_text("u", mutant_src, probe, deps)
    return text[:text.index("proof fn judge_probe")].count("\n") + 2


def evaluate(repo, unit, mutant_src, goal):
    """Evaluate a closed boolean expression with Verus: "true", "false" or "unknown"."""
    probe = f"proof fn judge_probe() {{\n    assert({goal}) by (compute);\n}}\n"
    line = probe_line(mutant_src, probe, spec_deps(Path(repo) / "core" / "src", unit))
    status, out = run_probe(repo, unit, mutant_src, probe)
    if status == "pass":
        return "true", out
    errors = [line for line in out.splitlines() if line.startswith("error")]
    refuted = len(errors) == 2 and SIMPLIFIES_TO_FALSE.match(errors[0]) and errors[1].startswith("error: aborting")
    if status == "error" and refuted and re.search(rf"--> \S*judge\.rs:{line}:", out):
        return "false", out
    return "unknown", out


def judge(repo, unit, mutant_path):
    repo = Path(repo)
    text = mutant_path.read_text()
    h = header(text)
    for field in ("mutant", "input"):
        if not h.get(field):
            raise SystemExit(f"{mutant_path}: header pdd-{field} is missing")
    spec = (repo / "core" / "src" / unit / "spec.rs").read_text()
    src = mutant_body(text)
    mm = rust_shapes.spec_fn(src, r"mutant_\w+")
    if not mm:
        raise SystemExit(f"{mutant_path}: no `pub open spec fn mutant_<name>`")
    check_single_item(mutant_path, src)
    target = rust_shapes.spec_of(mm["name"])
    m = rust_shapes.spec_fn(spec, re.escape(target)) if target in rust_shapes.spec_functions(spec) else None
    if not m:
        raise SystemExit(f"{mutant_path}: {mm['name']} replaces {target}, which the spec does not define")
    spec_params = params(m["params"])
    if [t for _, t in params(mm["params"])] != [t for _, t in spec_params] or mm["ret"] != m["ret"]:
        raise SystemExit(f"{mutant_path}: {mm['name']} must have the parameter and result types of {target}")
    args = h["input"].strip()
    if not (args.startswith("(") and args.endswith(")")):
        raise SystemExit(f"{mutant_path}: pdd-input must be a parenthesized argument list")
    if len(split_top(args[1:-1])) != len(spec_params):
        raise SystemExit(f"{mutant_path}: pdd-input must give exactly {len(spec_params)} arguments")
    call_m, call_s = f"{mm['name']}{args}", f"{target}{args}"

    statements = sorted((repo / "statements" / unit).glob("*.rs"))
    names = []
    for s in statements:
        code = strip_rust(s.read_text())
        if (re.search(STATEMENT_FN.format(name=re.escape(s.stem)), code)
                and rust_shapes.holds_target(code, s.stem)[0] == target):
            names.append(s.stem)
    if not names:
        raise SystemExit(f"no statements about {target} in statements/{unit}/")
    inner = ", ".join(split_top(args[1:-1]))  # rebuilt from its parts, so a trailing comma cannot break the call
    sep = ", " if inner else ""

    result = {"mutant": h["mutant"], "function": target, "input": args, "statements": names, "runs": []}

    def ask(question, goal):
        answer, out = evaluate(repo, unit, src, goal)
        result["runs"].append({"question": question, "goal": goal, "answer": answer})
        if answer == "unknown":
            result.setdefault("unknown_output", {})[question] = out[-2000:]
        return answer

    differs = ask("differs", f"{call_m} != {call_s}")
    if differs != "true":
        result["verdict"] = "not-different" if differs == "false" else "unknown"
        return result
    answers = {}
    for n in names:
        answers[n] = ask(f"{n} accepts", f"{n}({inner}{sep}{call_m})")
        if answers[n] == "false":
            result["verdict"] = "killed"
            result["killed_by"] = f"statements/{unit}/{n}.rs"
            return result
    result["verdict"] = "survivor" if all(a == "true" for a in answers.values()) else "unknown"
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("mutant", type=Path)
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    a = ap.parse_args()
    result = judge(a.repo, a.unit, a.mutant)
    print(json.dumps(result, indent=2))
    return {"killed": 0, "survivor": 1}.get(result["verdict"], 2)


if __name__ == "__main__":
    sys.exit(main())
