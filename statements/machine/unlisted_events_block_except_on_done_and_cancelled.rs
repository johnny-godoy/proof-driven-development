// pdd-status: provisional
// pdd-sha256: 6f735337ef0284a8069e465150c5d1867d78ec888b7f6c63e93a5d83622572e4
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, the state table (its From and Event columns: the pairs that no row lists); source/decision-0003.md Q1 ("The event is an error: the operation goes to Blocked and the event is routed like a need-info event") and the table "The machine after this decision" (row "A guard fails (rows 2, 3, 6, 9) ...": "Blocked, block count up by one, routed like need-info (Q1)"), with the need-info row of source/method-excerpt.md "Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second", source/decision-0002-excerpt.md Q1 ("The driver adds the question to the next questionnaire, marked as a second block") and source/decision-0003.md Q4 ("Like the second: to a human, through the next questionnaire") and the row "no row lists the event (except on Done and Cancelled)"; source/decision-0003.md C2 ("An event other than \"an upstream statement reopens\" (row 10) or \"a repair removes the node\" (row 11) leaves it Done, with no action") and the row "Stray event on Done | Rejected | The same (C2)"; source/decision-0003.md Q2 ("Cancelled is final: no event leaves it. A second removal is rejected, with no action") and the row "Any event on Cancelled | Rejected | The same (Q2)"
// pdd-claim: An event that no row of the table lists for the state of a Planned, Ready, Running, Gating or Blocked operation is an error: the operation goes to Blocked with its retry count kept, and the driver routes the event like a need-info event; the block routes to the orchestrator if the block count before the step is 0 and to the next questionnaire as a second block otherwise, and the block count goes up by one (it stays at 255, the largest value, since the count may not fall: a fall would send a later block to the orchestrator against Q4). On a Done operation, every event except "an upstream statement reopens" and "a repair removes the node" is rejected: the operation stays as it is, counters included, and the driver takes no action. On a Cancelled operation, every event, a second removal included, is rejected in the same way.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn unlisted_events_block_except_on_done_and_cancelled(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (
        (
            op.state != OpState::Done
            && op.state != OpState::Cancelled
            && ev != Event::RepairRemovesNode
            && !(op.state == OpState::Planned && ev == Event::PredecessorFinished)
            && !(op.state == OpState::Ready && ev == Event::SlotAssigned)
            && !(op.state == OpState::Running && ev == Event::ResultFileWritten)
            && !(op.state == OpState::Running && ev == Event::NeedInfo)
            && !(op.state == OpState::Running && ev == Event::TimeoutOrBudgetSpent)
            && !(op.state == OpState::Gating && ev == Event::AllGatesPass)
            && !(op.state == OpState::Gating && ev == Event::GateFails)
            && !(op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied)
        ) ==> (
            out.op.state == OpState::Blocked
            && out.op.retries_left == op.retries_left
            && out.op.blocks == (if op.blocks < 255 { op.blocks + 1 } else { 255 })
            && out.action == (Action::RouteEvent { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        )
    )
    && (
        (op.state == OpState::Done && ev != Event::UpstreamStatementReopens && ev != Event::RepairRemovesNode)
        ==> (out.op == op && out.action == Action::Rejected)
    )
    && (op.state == OpState::Cancelled ==> (out.op == op && out.action == Action::Rejected))
}

proof fn unlisted_events_block_except_on_done_and_cancelled_holds(op: Op, ev: Event, f: Facts)
    ensures unlisted_events_block_except_on_done_and_cancelled(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
