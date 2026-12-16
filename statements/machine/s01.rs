// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set"
// pdd-claim: When a predecessor of a Planned operation finishes, the operation becomes Ready with both counters kept and the driver adds it to the ready set if all predecessors are Done, and otherwise it stays Planned.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s01(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Planned && ev == Event::PredecessorFinished) ==> (
        if f.all_predecessors_done {
            out.op.state == OpState::Ready
            && out.op.retries_left == op.retries_left
            && out.op.blocks == op.blocks
            && out.action == Action::AddToReadySet
        } else {
            out.op.state == OpState::Planned
        }
    )
}

proof fn s01_holds(op: Op, ev: Event, f: Facts)
    ensures s01(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
