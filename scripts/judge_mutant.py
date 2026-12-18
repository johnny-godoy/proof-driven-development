#!/usr/bin/env python3
"""Judge one mutant of a spec function at its distinguishing input.

A mutant is a file mutants/<unit>/<id>.rs. It holds header lines and one
Verus spec function named mutant_step with the same parameters and result
type as spec_step:

    // pdd-mutant: machine/m01
    // pdd-input: (Status::Gating, Event::GateFail, Counters { ... })
    // pdd-idea: a failed gate always returns to Ready

    pub open spec fn mutant_step(...) -> ... { ... }

pdd-input is a tuple of Rust expressions, one for each parameter of
spec_step. Each statement is a file statements/<unit>/<name>.rs that defines
`pub open spec fn <name>(<the parameters of spec_step>, out: <its result>) -> bool`.

The judge builds a copy of the repository, adds a module with the mutant and
one probe, and asks the pinned Verus (with --no-cheating) to evaluate one
closed expression by `assert(...) by (compute)`. Verus then answers "true"
(it verifies), "false" (it reports that the expression simplifies to false)
or neither, which the judge records as "unknown". The questions:

1. differs: mutant_step(input) != spec_step(input). If this is false, the
   mutant equals the spec at this input: verdict "not-different".
2. for each statement S: S(input, mutant_step(input)). If this is false, S
   rejects the mutant's output at the input: verdict "killed by S" (the
   first such S, in file order). If it is true for every S: "survivor".

Anything else is "unknown". Only a refutation kills.

With --archive, a killed mutant is written as Verus text to stdout, ready to
append to core/src/<unit>/kills.rs: the mutant function renamed to
mutant_<id> and a proof that the killing statement rejects its output at the
input. The verify gate then replays the kill on every commit.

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

SPEC_FN = re.compile(r"pub\s+open\s+spec\s+fn\s+spec_step\s*\(([^)]*)\)\s*->\s*([^{]+?)\s*\{", re.S)
MUTANT_FN = re.compile(r"pub\s+open\s+spec\s+fn\s+mutant_step\s*\(([^)]*)\)\s*->\s*([^{]+?)\s*\{", re.S)
SIMPLIFIES_TO_FALSE = re.compile(r"^error: expression simplifies to (?:false|`.*`, which evaluates to false)$")
STATEMENT_FN = r"pub\s+open\s+spec\s+fn\s+{name}\s*\("


def params(text):
    """Split 'a: A, b: B' into [('a', 'A'), ('b', 'B')]."""
    out = []
    for part in [p.strip() for p in text.split(",") if p.strip()]:
        name, _, typ = part.partition(":")
        out.append((name.strip(), " ".join(typ.split())))
    return out


def split_top(text):
    """Split on commas that are not inside (), [] or {}; refuse unbalanced text."""
    parts, depth, cur = [], 0, ""
    for ch in text:
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
            if depth < 0:
                raise SystemExit("pdd-input has unbalanced brackets")
        if ch == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    if depth != 0:
        raise SystemExit("pdd-input has unbalanced brackets")
    if cur.strip():
        parts.append(cur)
    return [x.strip() for x in parts]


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
    """A mutant file holds exactly one item, `mutant_step`, and nothing that could hide a spec or statement name."""
    items = ITEM.findall(strip_rust(src))
    if len(items) != 1 or len(MUTANT_FN.findall(src)) != 1:
        raise SystemExit(f"{path}: a mutant file holds exactly one item, `pub open spec fn mutant_step`; "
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
        raise SystemExit(f"{path}: text after the end of `mutant_step`")


def module_text(unit, mutant_src, probe):
    return (
        "use vstd::prelude::*;\n"
        f"use crate::{unit}::spec::*;\n"
        "#[allow(unused_imports)]\n"
        "use crate::statements::*;\n\n"
        "verus! {\n\n"
        f"{mutant_src}\n"
        f"{probe}\n"
        "} // verus!\n"
    )


def run_probe(repo, unit, mutant_src, probe):
    """Verify the repository plus a judge module. Returns run_verus's status."""
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "tree"
        shutil.copytree(repo, work, ignore=shutil.ignore_patterns(".git", "__pycache__"))
        mod = work / "core" / "src" / unit / "mod.rs"
        (mod.parent / "judge.rs").write_text(module_text(unit, mutant_src, probe))
        mod.write_text(mod.read_text() + "\npub mod judge;\n")
        status, out = run_verus(work)
    return status, out


def probe_line(mutant_src, probe):
    """The line of the probe's assert in judge.rs, as module_text lays it out."""
    text = module_text("u", mutant_src, probe)
    return text[:text.index("proof fn judge_probe")].count("\n") + 2


def evaluate(repo, unit, mutant_src, goal):
    """Evaluate a closed boolean expression with Verus: "true", "false" or "unknown"."""
    probe = f"proof fn judge_probe() {{\n    assert({goal}) by (compute);\n}}\n"
    line = probe_line(mutant_src, probe)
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
    m = SPEC_FN.search(spec)
    if not m:
        raise SystemExit("spec_step not found in the spec")
    spec_params, spec_ret = params(m.group(1)), norm(m.group(2))
    src = mutant_body(text)
    mm = MUTANT_FN.search(src)
    if not mm:
        raise SystemExit(f"{mutant_path}: no `pub open spec fn mutant_step`")
    check_single_item(mutant_path, src)
    if [t for _, t in params(mm.group(1))] != [t for _, t in spec_params] or norm(mm.group(2)) != spec_ret:
        raise SystemExit(f"{mutant_path}: mutant_step must have the parameter and result types of spec_step")
    args = h["input"].strip()
    if not (args.startswith("(") and args.endswith(")")):
        raise SystemExit(f"{mutant_path}: pdd-input must be a parenthesized argument list")
    if len(split_top(args[1:-1])) != len(spec_params):
        raise SystemExit(f"{mutant_path}: pdd-input must give exactly {len(spec_params)} arguments")
    call_m, call_s = f"mutant_step{args}", f"spec_step{args}"

    statements = sorted((repo / "statements" / unit).glob("*.rs"))
    names = []
    for s in statements:
        if re.search(STATEMENT_FN.format(name=re.escape(s.stem)), s.read_text()):
            names.append(s.stem)
    if not names:
        raise SystemExit(f"no statements with a predicate in statements/{unit}/")
    inner = args[1:-1].strip()
    sep = ", " if inner else ""

    result = {"mutant": h["mutant"], "input": args, "statements": names, "runs": []}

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


def archive_text(mutant_path, result):
    text = mutant_path.read_text()
    ident = result["mutant"].split("/")[-1]
    src = mutant_body(text).replace("fn mutant_step", f"fn mutant_{ident}", 1)
    args = result["input"]
    inner = args[1:-1].strip()
    sep = ", " if inner else ""
    stmt = Path(result["killed_by"]).stem
    call = f"mutant_{ident}{args}"
    lines = [f"// {line.strip()[2:].strip()}" for line in text.splitlines() if line.strip().startswith("// pdd-")]
    lines.append(f"// pdd-killed-by: {result['killed_by']}")
    return (
        "\n".join(lines) + "\n" + src + "\n"
        f"proof fn kill_{ident}() {{\n"
        f"    assert({call} != spec_step{args}) by (compute);\n"
        f"    assert(!{stmt}({inner}{sep}{call})) by (compute);\n"
        "}\n"
    )


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("mutant", type=Path)
    ap.add_argument("--repo", default=str(ROOT))
    ap.add_argument("--unit", default="machine")
    ap.add_argument("--archive", action="store_true", help="print the kill archive text if killed")
    a = ap.parse_args()
    result = judge(a.repo, a.unit, a.mutant)
    if a.archive and result["verdict"] == "killed":
        print(archive_text(a.mutant, result))
    else:
        print(json.dumps(result, indent=2))
    return {"killed": 0, "survivor": 1}.get(result["verdict"], 2)


if __name__ == "__main__":
    sys.exit(main())
