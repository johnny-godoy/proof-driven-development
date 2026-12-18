// pdd-status: provisional
// pdd-sha256: 670a82d2fed89f42b0d7466d7de30948b9c8d36e3e1e32f60ce4b226e86a8af8
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer"; source/decision-0003.md Q1 ("The event is an error: the operation goes to Blocked and the event is routed like a need-info event") and the table "The machine after this decision" (row "A guard fails (rows 2, 3, 6, 9) ...": "Blocked, block count up by one, routed like need-info (Q1)"), with the need-info row of source/method-excerpt.md "Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second", source/decision-0002-excerpt.md Q1 ("The driver adds the question to the next questionnaire, marked as a second block") and source/decision-0003.md Q4 ("Like the second: to a human, through the next questionnaire")
// pdd-claim: When a Running operation writes its result file and the schema is valid, the operation becomes Gating with both counters kept and the driver pushes the branch and starts CI and the reviewer, and otherwise the event is an error: the operation goes to Blocked with its retry count kept, and the driver routes the event like a need-info event; the block routes to the orchestrator if the block count before the step is 0 and to the next questionnaire as a second block otherwise, and the block count goes up by one (it stays at 255, the largest value, since the count may not fall: a fall would send a later block to the orchestrator against Q4).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn running_moves_to_gating_when_result_valid(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Running && ev == Event::ResultFileWritten) ==> (
        if f.schema_valid {
            out.op.state == OpState::Gating
            && out.op.retries_left == op.retries_left
            && out.op.blocks == op.blocks
            && out.action == Action::PushBranchStartCiAndReviewer
        } else {
            out.op.state == OpState::Blocked
            && out.op.retries_left == op.retries_left
            && out.op.blocks == (if op.blocks < 255 { op.blocks + 1 } else { 255 })
            && out.action == (Action::RouteEvent { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        }
    )
}

proof fn running_moves_to_gating_when_result_valid_holds(op: Op, ev: Event, f: Facts)
    ensures running_moves_to_gating_when_result_valid(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
