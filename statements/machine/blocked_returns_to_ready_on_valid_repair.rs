// pdd-status: provisional
// pdd-sha256: 7ca351e58d602e99313d664d619b439caad3c7dde6a877ab44dc2d0c6d669a30
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Blocked | Answer or repair applied | Repair valid | Ready | Re-solve"; source/decision-0003.md Q3 ("An applied answer or repair resets the block count to zero, so the next block goes to the orchestrator again"), Q5 ("The retry count is kept; a repair that wants more retries must change the plan") and the row "Row 9, a valid repair | ... | Block count to zero, retry count kept (Q3, Q5)"; for the invalid repair: source/decision-0003.md Q1 ("The event is an error: the operation goes to Blocked and the event is routed like a need-info event") and the table "The machine after this decision" (row "A guard fails (rows 2, 3, 6, 9) ...": "Blocked, block count up by one, routed like need-info (Q1)"), with the need-info row of source/method-excerpt.md "Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second", source/decision-0002-excerpt.md Q1 ("The driver adds the question to the next questionnaire, marked as a second block") and source/decision-0003.md Q4 ("Like the second: to a human, through the next questionnaire")
// pdd-claim: When an answer or repair is applied to a Blocked operation and the repair is valid, the operation becomes Ready with its block count set to 0 and its retry count kept, and the driver re-solves, and otherwise the event is an error: the operation goes to Blocked with its retry count kept, and the driver routes the event like a need-info event; the block routes to the orchestrator if the block count before the step is 0 and to the next questionnaire as a second block otherwise, and the block count goes up by one (it stays at 255, the largest value, since the count may not fall: a fall would send a later block to the orchestrator against Q4) (so the operation stays Blocked).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn blocked_returns_to_ready_on_valid_repair(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied) ==> (
        if f.repair_valid {
            out.op.state == OpState::Ready
            && out.op.retries_left == op.retries_left
            && out.op.blocks == 0
            && out.action == Action::Resolve
        } else {
            out.op.state == OpState::Blocked
            && out.op.retries_left == op.retries_left
            && out.op.blocks == (if op.blocks < 255 { op.blocks + 1 } else { 255 })
            && out.action == (Action::RouteEvent { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        }
    )
}

proof fn blocked_returns_to_ready_on_valid_repair_holds(op: Op, ev: Event, f: Facts)
    ensures blocked_returns_to_ready_on_valid_repair(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
