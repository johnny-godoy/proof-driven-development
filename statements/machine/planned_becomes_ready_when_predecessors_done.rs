// pdd-status: reopened
// pdd-sha256: 683931b161c7af79db7624c16577b34a5f9c12110da36db134fb3d8ca02146a0
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set"
// pdd-claim: When a predecessor of a Planned operation finishes, the operation becomes Ready with both counters kept and the driver adds it to the ready set if all predecessors are Done, and otherwise the event is rejected and the operation stays as it is, counters included. The guard-false clause rests on "reading: a row applies only under its guard, and an event whose guard fails is rejected with the operation unchanged (state and both counters) and no driver action", with "Each retry starts a fresh session with the failure log" (only a retry uses the budget) and "If the same operation is blocked a second time" (only a block counts).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn planned_becomes_ready_when_predecessors_done(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Planned && ev == Event::PredecessorFinished) ==> (
        if f.all_predecessors_done {
            out.op.state == OpState::Ready
            && out.op.retries_left == op.retries_left
            && out.op.blocks == op.blocks
            && out.action == Action::AddToReadySet
        } else {
            out.op == op
            && out.action == Action::Rejected
        }
    )
}

proof fn planned_becomes_ready_when_predecessors_done_holds(op: Op, ev: Event, f: Facts)
    ensures planned_becomes_ready_when_predecessors_done(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
