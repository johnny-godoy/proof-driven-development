// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Gating | All gates pass | Every review finding has a disposition | Done | Merge, release successors, re-solve", with source/decision-0002-excerpt.md Q2
// pdd-claim: When all gates pass on a Gating operation, it becomes Done with both counters kept and the driver merges at once, releases successors and re-solves if every review finding has a disposition, and otherwise it stays Gating.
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
            out.op.state == OpState::Gating
        }
    )
}

proof fn s06_holds(op: Op, ev: Event, f: Facts)
    ensures s06(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
