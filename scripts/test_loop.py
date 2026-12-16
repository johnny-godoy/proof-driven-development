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

pub open spec fn s01(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    BODY
}

proof fn s01_holds(op: Op, ev: Event, f: Facts)
    ensures s01(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
"""
GOOD = ("(op.state == OpState::Gating && ev == Event::GateFails && op.retries_left > 0)"
        " ==> out.op.state == OpState::Ready")
IF_FORM = ("if op.state == OpState::Gating && ev == Event::GateFails && op.retries_left > 0 "
           "{ out.op.state == OpState::Ready } else { true }")
INPUT = "(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::GateFails, all_true())"
MUTANT = """// pdd-mutant: machine/m01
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
    lib = work / "core" / "src" / "lib.rs"
    lib.write_text(lib.read_text().replace("pub mod statements;\n", ""))
    (work / "statements" / "machine").mkdir(parents=True)
    (work / "statements" / "machine" / "s01.rs").write_text(text or STATEMENT.replace("BODY", body))
    (work / "mutants" / "machine").mkdir(parents=True)
    return work


def mutant(work, out, inp=INPUT):
    p = work / "mutants" / "machine" / "m01.rs"
    p.write_text(MUTANT.replace("INPUT", inp).replace("OUT", out))
    return p


def statement_cases():
    yield "accept good statement", {}, None
    yield "reject quantifier", {"body": "forall|x: u8| x == x"}, "uses a quantifier"
    yield "reject call to the spec", {"body": "out == spec_step(op, ev, f)"}, "calls `spec_step`"
    yield "reject missing claim", {"text": STATEMENT.replace("BODY", GOOD).replace("// pdd-claim", "// x")}, "pdd-claim is missing"
    yield "reject missing proof", {"text": STATEMENT.replace("BODY", GOOD).replace("s01_holds", "other")}, "no `proof fn s01_holds("


def judge_cases():
    yield "killed", GOOD, BLOCKED, INPUT, "killed"
    yield "survivor", GOOD, READY_NO_SPEND, INPUT, "survivor"
    yield "not different", GOOD, SAME, INPUT, "not-different"
    yield "killed when Verus names the false comparison", IF_FORM, BLOCKED, INPUT, "killed"
    yield "unknown when compute cannot decide", "vstd::pervasive::arbitrary::<bool>()", BLOCKED, INPUT, "unknown"


def main():
    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name, kw, expect in statement_cases():
            work = repo_with(tmp, **kw)
            findings = check_statements.check(work, "machine")
            ok = (not findings) if expect is None else any(expect in f for f in findings)
            failures += not ok
            print(f"{'ok  ' if ok else 'FAIL'}  statements: {name}" + ("" if ok else f": {findings}"))
        work = repo_with(tmp)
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
        work = repo_with(tmp)
        check_statements.wire(work, "machine")
        m = mutant(work, BLOCKED)
        result = judge_mutant.judge(work, "machine", m)
        kills = work / "core" / "src" / "machine" / "kills.rs"
        kills.write_text("use vstd::prelude::*;\nuse crate::machine::spec::*;\nuse crate::statements::*;\n\nverus! {\n\n"
                         + judge_mutant.archive_text(m, result) + "\n} // verus!\n")
        mod = work / "core" / "src" / "machine" / "mod.rs"
        mod.write_text(mod.read_text().replace("pub mod spec;", "pub mod spec;\npub mod kills;"))
        status, _ = run_verus(work)
        ok = status == "pass"
        failures += not ok
        print(f"{'ok  ' if ok else 'FAIL'}  judge: archived kill verifies ({status})")
    print("all controls behave as expected" if not failures else f"{failures} controls failed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
