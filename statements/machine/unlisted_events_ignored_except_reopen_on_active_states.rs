// pdd-status: provisional
// pdd-sha256: 5f6dda6717396574ae1081c4109de1b502098f4daa4717df4532bb7d1100284f
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, the state table (its From and Event columns: the pairs of state and event that no row lists; row "Any state | A repair removes the node" lists every state); source/decision-0004.md, answers "Planned operations ignore unexpected events" ("The event is ignored, as on a finished operation"), "A blocked operation ignores its session's timeout" ("A timeout on a stopped operation is ignored") and "Late or repeated events are ignored" ("Only an event that no rule could explain stops the operation"), the clarifications "The test for a late or repeated event" and "What still stops an operation" (item 2: "\"An upstream statement reopens\" on an operation that is Ready, Running, Gating or Blocked. Only Done applies this event, and an attempt never leaves Done, so no earlier step explains it"), the table "The machine after this decision" (rows "An event other than ... on Planned | ... | Ignored", "A timeout on Blocked | ... | Ignored", "Any other event that no row lists for Ready, Running, Gating or Blocked, except \"an upstream statement reopens\" | Error | Ignored", "\"An upstream statement reopens\" on Ready, Running, Gating or Blocked | Error | The same", "The block count at 255 | ... | The same, decided", "Done, Cancelled, and row 1 with its check false | Ignored | The same") and the sentence "\"Ignored\" is the existing action `Rejected`: the operation stays exactly as it is and the driver takes no action"; source/decision-0003.md Q1 ("The event is an error: the operation goes to Blocked and the event is routed like a need-info event"), with the need-info row of source/method-excerpt.md "Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second", source/decision-0002-excerpt.md Q1 ("The driver adds the question to the next questionnaire, marked as a second block") and source/decision-0003.md Q4 ("Like the second: to a human, through the next questionnaire"); source/decision-0003.md C2 ("An event other than \"an upstream statement reopens\" (row 10) or \"a repair removes the node\" (row 11) leaves it Done, with no action") and Q2 ("Cancelled is final: no event leaves it. A second removal is rejected, with no action")
// pdd-claim: For each pair of state and event that no row of the table lists, and for every event on Cancelled (a second removal included), whatever the facts: "an upstream statement reopens" on a Ready, Running, Gating or Blocked operation is an error: the operation goes to Blocked with its retry count kept, the block count goes up by one (it stays at 255), and the driver routes the event like a need-info event, to the orchestrator if the block count before the step is 0 and to the next questionnaire as a second block otherwise. Every other such pair is ignored: on Planned every event except "a predecessor finishes" and "a repair removes the node"; on Ready, Running, Gating and Blocked every other unlisted event (a timeout on Blocked included); on Done every event except "an upstream statement reopens" and "a repair removes the node"; and on Cancelled every event, a second removal included. An ignored event leaves the operation exactly as it is (state and both counters), and the driver takes no action (Rejected).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn unlisted_events_ignored_except_reopen_on_active_states(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (
        // "An upstream statement reopens" on Ready, Running, Gating or Blocked: an error.
        (
            (op.state == OpState::Ready || op.state == OpState::Running || op.state == OpState::Gating || op.state == OpState::Blocked)
            && ev == Event::UpstreamStatementReopens
        ) ==> (
            out.op.state == OpState::Blocked
            && out.op.retries_left == op.retries_left
            && out.op.blocks == (if op.blocks < 255 { op.blocks + 1 } else { 255 })
            && out.action == (Action::RouteEvent { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        )
    )
    && (
        // Every other pair that no row lists: ignored.
        (
            ev != Event::UpstreamStatementReopens || op.state == OpState::Planned || op.state == OpState::Cancelled
        ) && (
            op.state == OpState::Cancelled
            || (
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
            )
        ) ==> (
            out.op == op
            && out.action == Action::Rejected
        )
    )
}

proof fn unlisted_events_ignored_except_reopen_on_active_states_holds(op: Op, ev: Event, f: Facts)
    ensures unlisted_events_ignored_except_reopen_on_active_states(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
