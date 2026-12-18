"""Controls for check_statements.py and judge_mutant.py.

    VERUS=/path/to/verus python3 scripts/test_loop.py

Each control builds a temporary repository from the real core/ of this
repository plus fixture statements and mutants, then checks that the script
gives the expected answer. The judge controls run the pinned Verus, so this
takes about a minute.
"""

import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "stage0"))

import check_statements  # noqa: E402
import judge_mutant  # noqa: E402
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


def repo_with(tmp, body=GOOD, text=None):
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
    lib.write_text(lib.read_text().replace("pub mod statements;\n", ""))
    (work / "statements" / "machine").mkdir(parents=True)
    (work / "statements" / "machine" / "failed_gate_with_retries_goes_to_ready.rs").write_text(text or STATEMENT.replace("BODY", body))
    (work / "mutants" / "machine").mkdir(parents=True)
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
    yield "unknown when compute cannot decide", "vstd::pervasive::arbitrary::<bool>()", BLOCKED, INPUT, "unknown"


def refusal_cases():
    shadow = "\npub open spec fn failed_gate_with_retries_goes_to_ready(op: Op, ev: Event, f: Facts, out: StepResult) -> bool { false }\n"
    false_probe = "\nproof fn p() { assert(false) by (compute); }\n"
    yield "a mutant that shadows a statement", shadow, INPUT, "exactly one item"
    yield "a mutant that adds a failing proof", false_probe, INPUT, "exactly one item"
    yield "an input with the wrong number of arguments", "", "(Event::GateFails, all_true())", "exactly 3 arguments"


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
        failures += equivalence_controls()
    print("all controls behave as expected" if not failures else f"{failures} controls failed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
