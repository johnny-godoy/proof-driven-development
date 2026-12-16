// pdd-status: provisional
// pdd-sha256: 1d5191101e27a28cb2e43b4bb3ef1c74591bb044b910ee8e3e57c68f314b2701
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, the state table (its From and Event columns), the diagram caption "An operation reaches Done only through the gates", and the sentence "Every failure path leads back to Ready through a retry, an answer or a repair; any state can also end in Cancelled when a repair removes the node"
// pdd-claim: An event that no row of the table lists for the current state is rejected and leaves the operation as it is, counters included, and a Cancelled operation stays Cancelled under every event. reading: an event that no row lists for the state is rejected with the operation unchanged and no driver action (the table does not state it). reading: "end in Cancelled" makes Cancelled final; no row leaves it. What a second "repair removes the node" on a Cancelled operation does beyond staying Cancelled is OPEN and left free.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s05(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (
        (
            ev != Event::RepairRemovesNode
            && !(op.state == OpState::Planned && ev == Event::PredecessorFinished)
            && !(op.state == OpState::Ready && ev == Event::SlotAssigned)
            && !(op.state == OpState::Running && ev == Event::ResultFileWritten)
            && !(op.state == OpState::Running && ev == Event::NeedInfo)
            && !(op.state == OpState::Running && ev == Event::TimeoutOrBudgetSpent)
            && !(op.state == OpState::Gating && ev == Event::AllGatesPass)
            && !(op.state == OpState::Gating && ev == Event::GateFails)
            && !(op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied)
            && !(op.state == OpState::Done && ev == Event::UpstreamStatementReopens)
        ) ==> (
            out.op == op
            && out.action == Action::Rejected
        )
    )
    && (op.state == OpState::Cancelled ==> out.op.state == OpState::Cancelled)
}

proof fn s05_holds(op: Op, ev: Event, f: Facts)
    ensures s05(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
