"""Controls for check_statements.py and judge_mutant.py.

    VERUS=/path/to/verus python3 scripts/test_loop.py

Each control builds a temporary repository from the real core/ of this
repository plus fixture statements and mutants, then checks that the script
gives the expected answer. The judge controls run the pinned Verus, so this
takes about a minute.
"""

import contextlib
import io
import json
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "stage0"))

import check_statements  # noqa: E402
import count_checked_rules  # noqa: E402
import judge_mutant  # noqa: E402
import open_rules_by_part  # noqa: E402
from lib import run_verus  # noqa: E402

HEAD = """// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: method-excerpt.md, row 7
// pdd-claim: A failed gate with retries left sends the operation to Ready.
"""
STATEMENT = HEAD + """use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn failed_gate_with_retries_goes_to_ready(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    BODY
}

proof fn failed_gate_with_retries_goes_to_ready_holds(op: Op, ev: Event, f: Facts)
    ensures failed_gate_with_retries_goes_to_ready(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
"""
GOOD = ("(op.state == OpState::Gating && ev == Event::GateFails && op.retries_left > 0)"
        " ==> out.op.state == OpState::Ready")
IF_FORM = ("if op.state == OpState::Gating && ev == Event::GateFails && op.retries_left > 0 "
           "{ out.op.state == OpState::Ready } else { true }")
INPUT = "(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::GateFails, all_true())"
MUTANT = """// pdd-mutant: machine/failed_gate_changed_for_test
// pdd-input: INPUT
// pdd-idea: test
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::GateFails) => StepResult { op: OUT, action: Action::AttachFailureLogToNextBrief },
        _ => spec_step(op, ev, f),
    }
}
"""
BLOCKED = "Op { state: OpState::Blocked, retries_left: op.retries_left, blocks: op.blocks }"
READY_NO_SPEND = "Op { state: OpState::Ready, retries_left: op.retries_left, blocks: op.blocks }"
SAME = "Op { state: OpState::Ready, retries_left: (op.retries_left - 1) as u8, blocks: op.blocks }"


SECOND_FN = """
pub open spec fn spec_apply_twice(x: u8, h: spec_fn(u8) -> u8) -> u8 {
    h(h(x))
}
"""
SECOND_STATEMENT = HEAD + """use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn apply_twice_applies_h_two_times(x: u8, h: spec_fn(u8) -> u8, out: u8) -> bool {
    out == h(h(x))
}

proof fn apply_twice_applies_h_two_times_holds(x: u8, h: spec_fn(u8) -> u8)
    ensures apply_twice_applies_h_two_times(x, h, spec_apply_twice(x, h)),
{
}

} // verus!
"""
SECOND_MUTANT = """// pdd-mutant: machine/apply_once_for_test
// pdd-input: (3, |y: u8| (y / 2) as u8)
// pdd-idea: test
pub open spec fn mutant_apply_twice(x: u8, h: spec_fn(u8) -> u8) -> u8 {
    h(x)
}
"""


UNDECIDED = "vstd::pervasive::arbitrary::<bool>()"
UNSURE = f"({GOOD}) || {UNDECIDED}"  # holds of the spec, and Verus can say nothing about a wrong result


def repo_with(tmp, body=GOOD, text=None, second=False):
    work = Path(tmp) / "repo"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir()
    for d in ("core", "stage0"):
        shutil.copytree(ROOT / d, work / d, ignore=shutil.ignore_patterns("__pycache__", "statements.rs"))
    machine = work / "core" / "src" / "machine"
    for extra in ("step.rs",):
        (machine / extra).unlink(missing_ok=True)
    (machine / "mod.rs").write_text("use vstd::prelude::*;\n\nverus! {\n\npub mod spec;\n\n} // verus!\n")
    lib = work / "core" / "src" / "lib.rs"
    lib_text = lib.read_text().replace("pub mod statements;\n", "")
    for other in (work / "core" / "src").iterdir():  # the fixture is unit 1 alone
        if other.is_dir() and other.name != "machine":
            shutil.rmtree(other)
            lib_text = lib_text.replace(f"pub mod {other.name};\n", "")
    lib.write_text(lib_text)
    (work / "statements" / "machine").mkdir(parents=True)
    (work / "statements" / "machine" / "failed_gate_with_retries_goes_to_ready.rs").write_text(text or STATEMENT.replace("BODY", body))
    (work / "mutants" / "machine").mkdir(parents=True)
    if second:
        spec = machine / "spec.rs"
        t = spec.read_text()
        k = t.rindex("} // verus!")
        spec.write_text(t[:k] + SECOND_FN + "\n" + t[k:])
        (work / "statements" / "machine" / "apply_twice_applies_h_two_times.rs").write_text(SECOND_STATEMENT)
    return work


def mutant(work, out, inp=INPUT):
    p = work / "mutants" / "machine" / "failed_gate_changed_for_test.rs"
    p.write_text(MUTANT.replace("INPUT", inp).replace("OUT", out))
    return p


def statement_cases():
    yield "accept good statement", {}, None
    yield "reject quantifier", {"body": "forall|x: u8| x == x"}, "uses a quantifier"
    yield "reject call to the spec", {"body": "out == spec_step(op, ev, f)"}, "calls `spec_step`"
    yield "reject missing claim", {"text": STATEMENT.replace("BODY", GOOD).replace("// pdd-claim", "// x")}, "pdd-claim is missing"
    helper = STATEMENT.replace("BODY", "out == h(op, ev, f)").replace(
        "pub open spec fn failed_gate_with_retries_goes_to_ready", "pub open spec fn h(op: Op, ev: Event, f: Facts) -> StepResult { spec_step(op, ev, f) }\n\npub open spec fn failed_gate_with_retries_goes_to_ready")
    yield "reject a helper that restates the spec", {"text": helper}, "defines one spec function"
    weak = STATEMENT.replace("BODY", GOOD).replace("ensures failed_gate_with_retries_goes_to_ready(op, ev, f, spec_step(op, ev, f)),", "ensures true,")
    yield "reject a proof that does not use the spec", {"text": weak}, "must ensure `failed_gate_with_retries_goes_to_ready("
    yield "reject a statement missing from the wiring list", {"unwired": True}, "does not include"
    yield "reject missing proof", {"text": STATEMENT.replace("BODY", GOOD).replace("failed_gate_with_retries_goes_to_ready_holds", "other")}, "`proof fn failed_gate_with_retries_goes_to_ready_holds(...)` must ensure"


def judge_cases():
    yield "killed", GOOD, BLOCKED, INPUT, "killed"
    yield "survivor", GOOD, READY_NO_SPEND, INPUT, "survivor"
    yield "not different", GOOD, SAME, INPUT, "not-different"
    yield "killed when Verus names the false comparison", IF_FORM, BLOCKED, INPUT, "killed"
    yield "unknown when compute cannot decide", UNDECIDED, BLOCKED, INPUT, "unknown"
    yield "killed when the input ends in a comma", GOOD, BLOCKED, INPUT[:-1] + ",)", "killed"


def several_statements_controls(tmp):
    """The judge asks about all statements in one run: the kill must go to the one that rejects the mutant."""
    failures = 0
    rejects, name = "zz_rejects_the_mutant", "failed_gate_with_retries_goes_to_ready"
    for what, first, second, expect in (
            ("the statement that rejects it gets the kill, not one that accepts it", "true", GOOD, "killed"),
            ("a statement that Verus cannot evaluate does not hide a kill", UNSURE, GOOD, "killed"),
            ("a statement that Verus cannot evaluate is no survivor", UNSURE, "true", "unknown"),
            ("a mutant that every statement accepts survives", "true", "true", "survivor")):
        work = repo_with(tmp, body=first)
        other = STATEMENT.replace("BODY", second).replace(name, rejects)
        (work / "statements" / "machine" / f"{rejects}.rs").write_text(other)
        check_statements.wire(work, "machine")
        r = judge_mutant.judge(work, "machine", mutant(work, BLOCKED))
        by = f"statements/machine/{rejects}.rs" if expect == "killed" else None
        ok = (r["verdict"], r.get("killed_by")) == (expect, by)
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  judge: {what}" + ("" if ok else f": {r}"))
    return failures


def refusal_cases():
    shadow = "\npub open spec fn failed_gate_with_retries_goes_to_ready(op: Op, ev: Event, f: Facts, out: StepResult) -> bool { false }\n"
    false_probe = "\nproof fn p() { assert(false) by (compute); }\n"
    yield "a mutant that shadows a statement", shadow, INPUT, "exactly one item"
    yield "a mutant that adds a failing proof", false_probe, INPUT, "exactly one item"
    yield "an input with the wrong number of arguments", "", "(Event::GateFails, all_true())", "exactly 3 arguments"


def second_function_controls(tmp):
    """A unit with two functions under mutation: each mutant meets only the statements about its own function."""
    failures = 0

    def report(ok, label, got=""):
        nonlocal failures
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  two functions: {label}" + ("" if ok else f": {got}"))

    work = repo_with(tmp, second=True)
    check_statements.wire(work, "machine")
    findings = check_statements.check(work, "machine")
    report(not findings, "accept a statement about the second function", findings)
    (work / "core/src/machine/impl_fixture.rs").write_text(
        "fn step(op: Op, ev: Event, f: Facts) -> (r: StepResult)\n    ensures\n        "
        "failed_gate_with_retries_goes_to_ready(op, ev, f, r),\n{\n}\n")
    findings = check_statements.check_implementations(work, "machine", [("core/src/machine/impl_fixture.rs", "step")])
    report(any("no --implementation names `apply_twice`" in x for x in findings),
           "an implementation per function is required", findings)
    (work / "core/src/machine/impl_fixture2.rs").write_text(
        "fn apply_twice(x: u8, Ghost(h): Ghost<spec_fn(u8) -> u8>, hx: u8) -> (r: u8)\n    requires\n        hx == h(x),\n"
        "    ensures\n        apply_twice_applies_h_two_times(x, h, r),\n{\n}\n")
    findings = check_statements.check_implementations(work, "machine", [("core/src/machine/impl_fixture.rs", "step"),
                                                                        ("core/src/machine/impl_fixture2.rs", "apply_twice")])
    report(not findings, "accept an implementation with a requires clause", findings)
    r = judge_mutant.judge(work, "machine", mutant(work, BLOCKED))
    report(r["verdict"] == "killed" and r["statements"] == ["failed_gate_with_retries_goes_to_ready"],
           "a mutant of spec_step meets only the statements about spec_step", r)
    p = work / "mutants" / "machine" / "apply_once_for_test.rs"
    p.write_text(SECOND_MUTANT)
    r = judge_mutant.judge(work, "machine", p)
    report(r["verdict"] == "killed" and r["killed_by"].endswith("apply_twice_applies_h_two_times.rs"),
           "a mutant of the second function is judged by its statement", r)
    p.write_text(SECOND_MUTANT.replace("mutant_apply_twice", "mutant_apply_thrice"))
    try:
        r = judge_mutant.judge(work, "machine", p)
        report(False, "refuse a mutant of a function the spec does not define", r["verdict"])
    except SystemExit as e:
        report("which the spec does not define" in str(e), "refuse a mutant of a function the spec does not define", e)
    import mutate_spec
    work_items = mutate_spec.mechanical_mutants((work / "core/src/machine/spec.rs").read_text())
    report(all(n.endswith(("_in_step", "_in_apply_twice")) for n in work_items),
           "mechanical mutant names say which function they change", [n for n in work_items][:3])
    return failures


def two_unit_controls():
    """Controls on the real tree, which has two units: the parts of the scripts that only a second unit reaches."""
    import mutate_code
    import mutate_spec
    import rust_shapes
    import run_mutants
    failures = 0

    def report(ok, label, got=""):
        nonlocal failures
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  two units: {label}" + ("" if ok else f": {got}"))

    with tempfile.TemporaryDirectory() as tmp:
        for unit in ("machine", "receipts", "gate_plan"):
            work = Path(tmp) / unit
            shutil.copytree(ROOT, work, ignore=shutil.ignore_patterns(".git", "__pycache__", "mutants"))
            judge_mutant.keep_one_unit(work, unit)
            wiring = (work / "core/src/statements.rs").read_text()
            others = [u for u in ("machine", "receipts", "gate_plan") if u != unit]
            report(f"/statements/{unit}/" in wiring and not any(f"/statements/{o}/" in wiring for o in others)
                   and wiring.rstrip().endswith("} // verus!"), f"keep_one_unit({unit}) keeps only its wiring", wiring[-200:])
            status, _ = run_verus(work)
            report(status == "pass", f"keep_one_unit({unit}) leaves a crate that verifies", status)
    spec = (ROOT / "core/src/receipts/spec.rs").read_text()
    inputs = mutate_spec.listed_inputs(ROOT, "receipts", "spec_verify")
    report(len(inputs) >= 9 and all(not x.rstrip(")").rstrip().endswith(",") for x in inputs)
           and any("example_hash(Entry" in x for x in inputs),
           "candidate inputs come from the golden cases and candidates.toml, without trailing commas", inputs[:2])
    work = mutate_spec.mechanical_mutants(spec)
    report(work and all(n.endswith(("_in_append", "_in_verify")) or "_in_append_" in n or "_in_verify_" in n for n in work)
           and all(v[0] in mutate_spec.SEQUENCE_OPS for v in work.values()),
           "receipts gets only sequence operators, named by function", list(work)[:3])
    machine = mutate_spec.mechanical_mutants((ROOT / "core/src/machine/spec.rs").read_text())
    report(not any(v[0] in mutate_spec.SEQUENCE_OPS for v in machine.values()), "unit 1 gets no sequence operators")
    proven, findings = run_mutants.proven_equivalents(ROOT, "receipts", work)
    report("keep_only_the_new_entry_at_line_3_in_append" in proven and not findings,
           "the proven equivalent of unit 2 matches its copy", findings)
    with tempfile.TemporaryDirectory() as tmp:
        complete = Path(tmp) / "core/src/receipts/complete.rs"
        complete.parent.mkdir(parents=True)
        text = (ROOT / "core/src/receipts/complete.rs").read_text()
        stale = text.replace("seq![Entry { content: content, prev: Seq::<u8>::empty() }]",
                             "seq![Entry { content: content, prev: seq![0u8] }]", 1)
        complete.write_text(stale)
        proven, _ = run_mutants.proven_equivalents(Path(tmp), "receipts", work)
        report(not proven, "a stale copy of the unit 2 equivalent is refused", proven)
        name = "skip_the_check_of_the_earlier_entries_in_verify"
        copy = work[name][2].replace("fn mutant_verify", f"fn mutant_{name}", 1).replace(
            "mutant_verify(hash, chain.drop_last())", "spec_verify(hash, chain.drop_last())")
        if "spec_verify(hash" not in copy:  # this mutant drops the recursive call; use one that keeps it
            name = "negate_the_comparison_of_line_9_in_verify"
            copy = work[name][2].replace("fn mutant_verify", f"fn mutant_{name}", 1).replace(
                "mutant_verify(hash, chain.drop_last())", "spec_verify(hash, chain.drop_last())")
        complete.write_text(copy + f"proof fn {name}_is_equivalent() {{}}\n")
        proven, _ = run_mutants.proven_equivalents(Path(tmp), "receipts", work)
        report(name not in proven, "a copy whose recursion calls the spec, not itself, is refused", proven)
    chain = (ROOT / "core/src/receipts/chain.rs").read_text()
    blocks = [(m.start(), rust_shapes.closing(chain, m.end() - 1)) for m in re.finditer(r"\bproof\s*\{", chain)]
    logic = """pub fn all_small(xs: &Vec<u8>, limit: u8) -> (r: bool)
    ensures
        r == (xs.len() > 0 && small(xs@)),
{
    let ghost all = xs@ == xs@;
    let mut ok = xs.len() > 0;
    let mut i: usize = 0;
    while i < xs.len()
        invariant
            ok == small(xs@.take(i as int)),
        decreases xs.len() - i,
    {
        ok = ok && xs[i] <= limit;
        i += 1;
    }
    assert(ok == small(xs@));
    ok
}
"""
    muts = [("op", 1, "a", "b", str(k)) for k in range(7)]  # one line can have the same change several times
    names = mutate_code.patch_names(muts)
    parts = [mutate_code.part_of(names, (k, 3)) for k in (1, 2, 3)]
    assert len(set(names)) == 7 and sorted(sum(parts, [])) == sorted(names), names
    got = sorted((op, logic[i:j], repl) for op, i, j, repl in mutate_code.sequence_sites(logic) if op != "start-index")
    report(got == [("add-step", "i += 1;", "i += 2;"), ("and-or", "&&", "||"), ("value-test", "<=", "<"),
                   ("value-test", ">", ">=")],
           "code mutants change the logic of values, and leave contracts, invariants, asserts and loop tests alone", got)
    sites = list(mutate_code.sequence_sites(chain))
    report(sites and not any(a <= i < b for _, i, _, _ in sites for a, b in blocks),
           "no code mutant lands inside a proof block", len(sites))
    report(rust_shapes.split_top("a < b, Map<K, V>, x >= 2") == ["a < b", "Map<K, V>", "x >= 2"],
           "a comparison in an input does not break the split")
    snippet = """pub open spec fn mutant_walk(xs: Seq<u8>, ys: Seq<u8>) -> Verdict
    decreases xs.len(),
{
    if xs.len() == 0 {
        Verdict::Pass
    } else if xs[0] != ys[0] {
        Verdict::Fail
    } else {
        mutant_walk(xs.drop_first(), ys.drop_first())
    }
}
"""
    found = list(mutate_spec.sequence_sites(snippet, {"Verdict": ["Pass", "Fail"]}))
    ops = [(op, snippet[i:j], repl) for op, i, j, repl, _ in found]
    report(("never-branch", "xs.len() == 0", "false") not in ops and ("always-branch", "xs.len() == 0", "true") in ops,
           "a test `s.len() == 0` that guards an index is never made false", ops)
    report(("other-variant", "Verdict::Pass", "Verdict::Fail") in ops and ("negate-ne", " != ", " == ") in ops
           and ("never-branch", "xs[0] != ys[0]", "false") in ops,
           "enum variants swap, inequalities negate, other branches are skipped", ops)
    report(("no-advance", "ys.drop_first()", "ys") in ops and ("no-advance", "xs.drop_first()", "xs") not in ops,
           "a recursive call keeps advancing its decreasing measure", ops)
    matched = """pub open spec fn mutant_pick(xs: Seq<u8>) -> Option<u8>
{
    match first(xs) {
        None => None,
        Some(x) => Some(x),
    }
}
"""
    found = [(op, matched[i:j]) for op, i, j, _, _ in mutate_spec.sequence_sites(matched, {})]
    report(found.count(("no-result", "Some(x)")) == 1, "no-result changes a result, not a match pattern", found)
    plan = """pub open spec fn mutant_plan(gs: Seq<Gate>, cs: Seq<u8>) -> Seq<Gate>
    decreases gs.len(),
{
    if gs.len() == 0 {
        Seq::empty()
    } else if gs.len() != cs.len() {
        Seq::empty()
    } else {
        insert_by_cost_rank(mutant_plan(gs.drop_last(), cs), gs.last())
    }
}
"""
    found = [(op, plan[i:j], repl) for op, i, j, repl, _ in mutate_spec.sequence_sites(plan, {})]
    report(("no-sort", "insert_by_cost_rank(mutant_plan(gs.drop_last(), cs), gs.last())",
            "mutant_plan(gs.drop_last(), cs).push(gs.last())") in found
           and ("first-not-last", "gs.last()", "gs[0]") in found,
           "no-sort appends unsorted, and first-not-last reads s.last()", found)
    report(not any(op == "negate-ne" or (op == "never-branch" and site.startswith("gs.len()")) for op, site, _ in found),
           "a length test of the recursive measure is neither skipped over nor negated", found)
    listed = """pub open spec fn mutant_allowed(d: Kind, xs: Seq<u8>, day: u32) -> bool
    decreases xs.len(),
{
    &&& xs.len() > 0
    &&& is_name(xs)
    &&& {
        ||| match d {
            Kind::Free => true,
            Kind::Dated(due) => is_name(xs) && day <= due,
        }
        ||| mutant_allowed(d, xs.drop_last(), day)
    }
}
"""
    found = [(op, listed[i:j], repl) for op, i, j, repl, _ in mutate_spec.sequence_sites(listed, {})]
    report(("drop-condition", "is_name(xs)", "true") in found
           and ("drop-choice", "mutant_allowed(d, xs.drop_last(), day)", "false") in found,
           "a `&&&` condition and a `|||` choice are dropped", found)
    report(not any(op == "drop-condition" and site == "xs.len() > 0" for op, site, _ in found),
           "the length test that guards the recursive call is not dropped", found)
    report(("flip-arm", "true", "false") in found and ("move-bound", "<=", "<") in found
           and {repl for op, _, repl in found if op == "drop-side"} == {"is_name(xs)", "day <= due"},
           "a match arm flips, a bound moves, and each side of `&&` is dropped", found)
    block = """pub open spec fn mutant_all(xs: Seq<u8>) -> bool
    decreases xs.len(),
{
    xs.len() == 0 || {
        &&& xs.last() > 0
        &&& mutant_all(xs.drop_last())
    }
}
"""
    found = [(op, block[i:j], repl) for op, i, j, repl, _ in mutate_spec.sequence_sites(block, {})]
    report([x for x in found if x[0] == "skip-check"] == [("skip-check", "xs.len() == 0", "true")],
           "a comparison before `|| {` is skipped without its `{`, so the mutant compiles", found)
    return failures


def equivalence_controls():
    """run_mutants.py accepts a proven equivalent only if complete.rs holds a matching copy."""
    import mutate_spec
    import run_mutants
    failures = 0
    spec = (ROOT / "core/src/machine/spec.rs").read_text()
    work = mutate_spec.mechanical_mutants(spec)
    name = "drop_row_running_need_info"
    copy = work[name][2].replace("fn mutant_step", f"fn mutant_{name}", 1)
    proof = f"proof fn {name}_is_equivalent(op: Op, ev: Event, f: Facts) {{}}\n"
    with tempfile.TemporaryDirectory() as tmp:
        complete = Path(tmp) / "core/src/machine/complete.rs"
        complete.parent.mkdir(parents=True)
        for label, text, expect in [
            ("accept a matching copy", copy + proof, True),
            ("refuse a stale copy", copy.replace("OpState::Ready", "OpState::Done", 1) + proof, False),
        ]:
            complete.write_text(text)
            proven, _ = run_mutants.proven_equivalents(Path(tmp), "machine", work)
            ok = (name in proven) == expect
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  equivalents: {label}")
    return failures


def interview_controls():
    """What the gate of the spec asks when the requirements come from an interview, with the cases that must pass."""
    import types

    import unit_gate
    comments = "// R1: a holder.\n// OPEN R2: which one?\n"
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "requirements").mkdir()
        (work / "requirements/u.toml").write_text('[[requirement]]\nid = "R1"\n[[requirement]]\nid = "R2"\n')
        (work / "glossary.toml").write_text('[[term]]\nword = "file holder"\n[[term]]\nword = "state"\n')
        for name, sources, text, expect in (
            ("accept each number and each word", ["requirements/u.toml"], comments + "pub struct FileHolder {}", None),
            ("accept a type of two words", ["requirements/u.toml"], comments + "pub enum FileHolderState {}", None),
            ("accept a new word with its meaning", ["requirements/u.toml"],
             comments + "// NEW WORD: Pair: two numbers\npub struct Pair {}", None),
            ("accept a source with no numbers", ["docs/standard.md"], "pub struct Pair {}", None),
            ("reject a number that is only in the code", ["requirements/u.toml"], "// R1\npub const R2: u8 = 1;", "requirement R2"),
            ("reject a longer number", ["requirements/u.toml"], "// R1, R22\n", "requirement R2"),
            ("reject a type with a part of a word", ["requirements/u.toml"], comments + "pub struct Holder {}", "type Holder"),
            ("reject a type with one word too many", ["requirements/u.toml"], comments + "pub struct StatePair {}", "type StatePair"),
            ("reject a new word for another type", ["requirements/u.toml"],
             comments + "// NEW WORD: Pairs: two\npub struct Pair {}", "type Pair"),
        ):
            unit = types.SimpleNamespace(repo=work, requirements=sources)
            with contextlib.redirect_stdout(io.StringIO()):
                findings = unit_gate.numbers_and_words(unit, text, unit_gate.strip_rust(text))
            ok = not findings if expect is None else len(findings) == 1 and expect in findings[0]
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  interview: {name}" + ("" if ok else f": {findings}"))
    return failures


def step_gate_controls():
    """The gates of a unit's steps accept the example unit, and reject each negative control for the reason that it names."""
    import unit_gate
    failures = 0
    # The unit that the controls change is good work, so each refusal is about the change. For the attack its mutant is new.
    for step in unit_gate.STEPS:
        with tempfile.TemporaryDirectory() as tmp:
            tree = shutil.copytree(unit_gate.EXAMPLE, Path(tmp) / "tree")
            findings = unit_gate.run(step, tree, "library", tree)
        print(f"{'FAIL' if findings else 'ok  '}  step gate: {step}, accept the example unit")
        failures += bool(findings)
        print("\n".join(findings), end="\n" if findings else "")
    for case in sorted((ROOT / ".pdd" / "controls").glob("unit-*/*/")):
        step = case.parent.name.removeprefix("unit-")
        r = subprocess.run([sys.executable, str(ROOT / "scripts" / "unit_gate.py"), step], cwd=case,
                           capture_output=True, text=True)
        print(f"{'ok  ' if r.returncode == 1 else 'FAIL'}  step gate: {step}, {case.name}")
        if r.returncode != 1:
            failures += 1
            print(r.stdout[-1500:] + r.stderr[-1500:])
    return failures


def rule_count_controls():
    """count_checked_rules.py accepts the list of this repository, and refuses each planted fault."""
    row = '[[row]]\nid = "{}"\nsection = "s"\nrule = "r"\ndisposition = "{}"\n{}'
    matrix = "".join([row.format("R-0001", "Formalized", ""), row.format("R-0002", "Formalized", ""),
                      row.format("R-0003", "Excluded", ""), row.format("R-0004", "External validator", 'validator = "human:owner"\n')])
    good = '[[check]]\nby = ["statements/u/a.rs"]\nrules = ["R-0001"]\n'
    more = '[[check]]\nby = ["driver/tests/t.rs::it_works"]\nrules = ["R-0002"]\npartly = "x"\n'
    cases = [
        ("accept a list whose checks are there", good + more, None),
        ("refuse a statement that is not there", good.replace("a.rs", "b.rs"), "no such statement"),
        ("refuse a statement that is not frozen", good.replace("a.rs", "draft.rs"), "not frozen"),
        ("refuse a test that is not there", more.replace("it_works", "it_work"), "no such test"),
        ("refuse a function that is no test", more.replace("it_works", "helper"), "no such test"),
        ("refuse a control that is not there", good.replace("statements/u/a.rs", "stage0/controls/none"), "no such control"),
        ("refuse a file that is no check", good.replace("statements/u/a.rs", "README.md"), "no statement, test or control"),
        ("refuse an unknown rule", good.replace("R-0001", "R-0009"), "not in spec/coverage.toml"),
        ("refuse a rule that is left out", good.replace("R-0001", "R-0003"), "left out"),
        ("refuse a rule for a person", good.replace("R-0001", "R-0004"), "for a person"),
        ("refuse a rule with two checks", good + good, "has a check already"),
        ("refuse a part that does not say what is missing", more.replace('"x"', '" "'), "`partly` is empty"),
        ("refuse a check with no program", good.replace('"statements/u/a.rs"', ""), "`by` is empty"),
    ]
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        for name, text in {"spec/coverage.toml": matrix, "statements/u/a.rs": "// pdd-status: frozen\n",
                           "statements/u/draft.rs": "// pdd-status: red\n",
                           "driver/tests/t.rs": "#[test]\nfn it_works() {}\nfn helper() {}\n"}.items():
            (repo / name).parent.mkdir(parents=True, exist_ok=True)
            (repo / name).write_text(text)
        for name, text, expect in cases:
            (repo / "spec/checks.toml").write_text(text)
            problems, _ = count_checked_rules.read(repo)
            ok = not problems if expect is None else any(expect in p for p in problems)
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  rule count: {name}" + ("" if ok else f": {problems}"))
    problems, _ = count_checked_rules.read(ROOT)
    print(f"{'FAIL' if problems else 'ok  '}  rule count: every check of spec/checks.toml is there" + "".join(f"\n      {p}" for p in problems))
    return failures + bool(problems)


def open_rule_controls():
    """open_rules_by_part.py accepts the list of this repository, and refuses each planted fault."""
    row = '[[row]]\nid = "{}"\nsection = "s"\nrule = "r"\ndisposition = "Formalized"\n'
    step = '[[step]]\nid = "{}"\ntitle = "t"\n'
    part = '[[part]]\nstep = "{}"\nrules = [{}]\n'
    good = part.format("later", '"R-0002", "R-0003"')
    cases = [
        ("accept a list with each open rule once", good, None),
        ("accept a rule that got its check", good + part.format("ready", '"R-0001"'), None),
        ("accept a unit as a part", good.replace("later", "holders"), None),
        ("refuse an open rule without a part", part.format("later", '"R-0002"'), "R-0003 is open and has no part"),
        ("refuse a rule with two parts", good + part.format("holders", '"R-0002"'), "R-0002 has 2 parts"),
        ("refuse a rule that does not exist", good + part.format("holders", '"R-0009"'), "R-0009 is no rule"),
        ("refuse a part that is not in the plan", good.replace("later", "never"), "never is no step"),
        ("refuse a finished step with an open rule", good.replace("later", "ready"), "ready is done, but 2"),
    ]
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        for name, text in {"spec/coverage.toml": "".join(map(row.format, ["R-0001", "R-0002", "R-0003"])),
                           "spec/checks.toml": '[[check]]\nby = ["statements/u/a.rs"]\nrules = ["R-0001"]\n',
                           "statements/u/a.rs": "// pdd-status: frozen\n", "plan/units/holders.toml": "",
                           "plan/steps.toml": step.format("later") + step.format("ready") + 'state = "done"\n'}.items():
            (repo / name).parent.mkdir(parents=True, exist_ok=True)
            (repo / name).write_text(text)
        for name, text, expect in cases:
            (repo / "spec/open_rules.toml").write_text(text)
            problems, _ = open_rules_by_part.read(repo)
            ok = not problems if expect is None else any(expect in p for p in problems)
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  open rules: {name}" + ("" if ok else f": {problems}"))
    problems, _ = open_rules_by_part.read(ROOT)
    print(f"{'FAIL' if problems else 'ok  '}  open rules: every open rule of this repository has a part" + "".join(f"\n      {p}" for p in problems))
    return failures + bool(problems)


def claim_controls():
    """claims.py shows no claim stronger than its evidence, and its gate accepts this repository and rejects each negative control."""
    import claims
    failures = 0

    def report(name, ok, more=""):
        nonlocal failures
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  claims: {name}" + ("" if ok else f"\n{more[-1500:]}"))

    test = {"test": "driver/tests/plan.rs::x", "fault": [{"says": "f"}]}
    hashes = claims.hashes(ROOT)
    now = {**hashes, "verifier": "pass"}

    def level(piece, result="pass", fault="fail", **other):
        found = {"result": result, "faults": [{"says": "f", "result": fault}] if "fault" in piece else []}
        return claims.level(ROOT, piece, {**now, "tests": {claims.test_key(piece): found}, **other} if "test" in piece else {**now, **other}, hashes)[0]

    proof = {"proof": "statements/ready/nothing_starts_that_conflicts_with_another_holder.rs"}
    lemma = {"lemma": "core/src/unit_loop/complete.rs::loop_never_hangs"}
    for name, got, want in [
            ("a promised statement is proven on the code", level(proof), claims.PROVEN),
            ("a statement does not count when the verifier fails", level(proof, verifier="verify-fail"), claims.MISSING),
            ("a proof about older code does not count", level(proof, verified="old"), claims.MISSING),
            ("a lemma is only about the model", level(lemma), claims.MODEL),
            ("a test that finds its fault is a sample, and no proof", level(test), claims.SAMPLED),
            ("a test with no planted fault does not count", level({"test": test["test"]}), claims.MISSING),
            ("a test that misses its fault does not count", level(test, fault="pass"), claims.MISSING),
            ("a fault that does not compile shows nothing", level(test, fault="it did not run: error"), claims.MISSING),
            ("a test that fails does not count", level(test, result="fail"), claims.MISSING),
            ("a test of older code does not count", level(test, tested="old"), claims.MISSING)]:
        report(name, got == want, f"got {got}")
    report("a proof about the model and a test of the code do not compare",
           not claims.is_weaker(claims.MODEL, claims.SAMPLED) and not claims.is_weaker(claims.SAMPLED, claims.MODEL))
    code = claims.strip_rust((ROOT / "core/src/unit_loop/complete.rs").read_text())
    report("a lemma shows what it needs", "limit" in (claims.needs(code, "loop_never_hangs") or ""))

    def gate(folder):
        return subprocess.run([sys.executable, str(ROOT / "scripts/claims.py"), "gate"], cwd=folder, capture_output=True, text=True)

    cases = sorted((ROOT / ".pdd/controls/claims").iterdir())
    # The first one builds the driver and verifies the core, so more at once would be slower.
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(2) as pool:
        example = shutil.copytree(claims.EXAMPLE, Path(tmp) / "tree")
        good = ["this repository", "the example unit"]
        for case, r in zip([*good, *cases], pool.map(gate, [ROOT, example, *cases])):
            report(f"gate: {case if case in good else f'reject, {case.name}'}", r.returncode == (case not in good), r.stdout + r.stderr)
    return failures


def real_run_controls():
    """verify_on_this_computer.py finds a session that does not work, and collects the records of a run and nothing else."""
    import verify_on_this_computer as real
    failures = 0

    def report(name, ok):
        nonlocal failures
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  real run: {name}")

    def refuses(out, repo):
        try:
            real.collect(out, repo)
        except SystemExit as e:
            return str(e)
        return ""

    report("know the prompt of the driver", real.PROMPT in (ROOT / "driver/src/worker.rs").read_text())
    report("accept a session that writes the file", real.session_problem(["sh", "-c", "printf ready > ready.txt"]) is None)
    said = """echo '{"result": "Not logged in", "permission_denials": []}'; exit 1"""
    report("refuse a session that is not signed in, and say why", "Not logged in" in (real.session_problem(["sh", "-c", said]) or ""))
    with tempfile.TemporaryDirectory() as t:
        repo, config, out = Path(t, "repo"), Path(t, "config"), Path(t, "out")
        (repo / "plan").mkdir(parents=True)
        subprocess.run(["git", "init", "-q", str(repo)], check=True)
        (config / "projects/x").mkdir(parents=True)
        report("refuse to collect when nothing ran", "nothing ran" in refuses(out, repo))
        log = json.dumps({"content": {"time": 1000, "note": f"{Path.home()}/x"}, "prev": ""}) + "\n"
        (repo / "plan/events.jsonl").write_text(log)
        report("refuse a directory in the clone", "outside this clone" in refuses(repo / "out", repo))
        (repo / "plan/lock").touch()
        report("refuse to collect during a run", "plan/lock exists" in refuses(out, repo))
        (repo / "plan/lock").unlink()

        def transcript(name, prompt, second):
            tool = {"type": "tool_use", "name": "Skill", "input": {"skill": "code-review", "args": "a secret"}}
            time = f"1970-01-01T01:00:{second}Z"
            lines = [{"type": "user", "timestamp": time, "message": {"content": prompt}},
                     {"type": "assistant", "timestamp": time, "message": {"model": "m", "content": [tool]}}]
            (config / "projects/x" / name).write_text("\n".join(map(json.dumps, lines)))

        transcript("of-pdd.jsonl", f"Read /b {real.PROMPT}", 10)
        transcript("of-the-owner.jsonl", "my private question", 20)
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            real.collect(out, repo, config)
        text = (out / "summary.json").read_text()
        sessions = json.loads(text)["sessions"]
        report("collect only the sessions of pdd", len(sessions) == 1 and sessions[0]["skills"] == ["code-review"])
        report("collect no text of a session", "secret" not in text and "private question" not in text)
        report("copy the log unchanged", (out / "events.jsonl").read_text() == log)
        report("name the line with the home directory", "events.jsonl:1 holds the home directory" in printed.getvalue())
    return failures


def main():
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name, kw, expect in statement_cases():
            kw = dict(kw)
            unwired = kw.pop("unwired", False)
            work = repo_with(tmp, **kw)
            if not unwired:
                check_statements.wire(work, "machine")
            findings = check_statements.check(work, "machine")
            ok = (not findings) if expect is None else any(expect in f for f in findings)
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  statements: {name}" + ("" if ok else f": {findings}"))
        work = repo_with(tmp)
        (work / "core/src/machine/impl_fixture.rs").write_text(
            "fn step(op: Op, ev: Event, f: Facts) -> (r: StepResult)\n    ensures\n        true,\n{\n}\n")
        findings = check_statements.check_implementation(work, "machine", "core/src/machine/impl_fixture.rs", "step")
        ok = any("does not ensure failed_gate_with_retries_goes_to_ready" in x for x in findings)
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  statements: reject an implementation that leaves a statement out")
        check_statements.wire(work, "machine")
        status, _ = run_verus(work)
        ok = status == "pass"
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  statements: wired crate verifies ({status})")
        for name, body, out, inp, expect in judge_cases():
            work = repo_with(tmp, body=body)
            check_statements.wire(work, "machine")
            result = judge_mutant.judge(work, "machine", mutant(work, out, inp))
            ok = result["verdict"] == expect
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  judge: {name} ({result['verdict']})")
        for name, extra, inp, expect in refusal_cases():
            work = repo_with(tmp)
            check_statements.wire(work, "machine")
            m = mutant(work, READY_NO_SPEND, inp)
            m.write_text(m.read_text() + extra)
            try:
                result = judge_mutant.judge(work, "machine", m)
                ok, got = False, result["verdict"]
            except SystemExit as e:
                ok, got = expect in str(e), str(e)
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  judge: refuse {name}" + ("" if ok else f": {got}"))
        failures += several_statements_controls(tmp)
        failures += second_function_controls(tmp)
        failures += two_unit_controls()
        failures += equivalence_controls()
        failures += interview_controls() + step_gate_controls() + rule_count_controls() + open_rule_controls() + claim_controls() + real_run_controls()
    print("all controls behave as expected" if not failures else f"{failures} controls failed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
