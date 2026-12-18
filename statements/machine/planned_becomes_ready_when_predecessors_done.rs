// pdd-status: provisional
// pdd-sha256: 91c1ec9ff62ae105ece9a2e9019db6134204f00c64b5c67df88a64e98d2d13e7
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set"; source/decision-0003.md C1 ("When \"a predecessor finishes\" and not all predecessors are Done, the operation stays Planned and the driver does nothing. This is the normal case for an operation with several predecessors, not an error") and the row "Row 1 guard fails | Rejected, operation unchanged | The same (C1)"; source/decision-0004.md, answer "Planned operations ignore unexpected events" ("The event is ignored, as on a finished operation. Only \"all predecessors finished\" makes it ready"), the row "Done, Cancelled, and row 1 with its check false | Ignored | The same" and the sentence "\"Ignored\" is the existing action `Rejected`: the operation stays exactly as it is and the driver takes no action"
// pdd-claim: When a predecessor of a Planned operation finishes, whatever the other facts: if all predecessors are Done, the operation becomes Ready with both counters kept and the driver adds it to the solver's ready set; otherwise the event is ignored: the operation stays exactly as it is (state and both counters) and the driver takes no action (Rejected). This is not an error, so the block count does not change.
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
