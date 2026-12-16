// pdd-status: provisional
// pdd-sha256: 9b11f1f9d2ea23131bec231174d4749fe36cfc5fd5c20d4d1e937f88226a1c07
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Gating | All gates pass | Every review finding has a disposition | Done | Merge, release successors, re-solve", with source/decision-0002-excerpt.md Q2
// pdd-claim: When all gates pass on a Gating operation, it becomes Done with both counters kept and the driver merges at once, releases successors and re-solves if every review finding has a disposition, and otherwise the event is rejected and the operation stays as it is, counters included (no merge). The guard-false clause rests on "reading: a row applies only under its guard, and an event whose guard fails is rejected with the operation unchanged (state and both counters) and no driver action", with "Each retry starts a fresh session with the failure log" (only a retry uses the budget) and "If the same operation is blocked a second time" (only a block counts).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s06(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Gating && ev == Event::AllGatesPass) ==> (
        if f.every_finding_disposed {
            out.op.state == OpState::Done
            && out.op.retries_left == op.retries_left
            && out.op.blocks == op.blocks
            && out.action == Action::MergeReleaseSuccessorsResolve
        } else {
            out.op == op
            && out.action == Action::Rejected
        }
    )
}

proof fn s06_holds(op: Op, ev: Event, f: Facts)
    ensures s06(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
