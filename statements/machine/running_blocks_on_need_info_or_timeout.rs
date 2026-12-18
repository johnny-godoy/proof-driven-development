// pdd-status: provisional
// pdd-sha256: 44b3dae2f78da870d17f86ddd3c98026e172b7c90c9af5c348b5274cacc3aeec
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table rows "Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second" and "Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for inspection, and route the event as above"; source/decision-0002-excerpt.md Q1 ("The driver adds the question to the next questionnaire, marked as a second block"); source/decision-0003.md Q4 ("Like the second: to a human, through the next questionnaire") and the row "A third or later block | ... | Next questionnaire (Q4)"
// pdd-claim: A need-info event or a timeout or spent budget moves a Running operation to Blocked whatever the facts, with its retry count kept; on a need-info event the driver routes the event, and on a timeout it stops the session, keeps the worktree and routes the event; the block routes to the orchestrator if the block count before the step is 0 and to the next questionnaire as a second block otherwise, and the block count goes up by one (it stays at 255, the largest value, since the count may not fall: a fall would send a later block to the orchestrator against Q4).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn running_blocks_on_need_info_or_timeout(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Running && (ev == Event::NeedInfo || ev == Event::TimeoutOrBudgetSpent)) ==> (
        out.op.state == OpState::Blocked
        && out.op.retries_left == op.retries_left
        && out.op.blocks == (if op.blocks < 255 { op.blocks + 1 } else { 255 })
        && (if ev == Event::NeedInfo {
            out.action == (Action::RouteEvent { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        } else {
            out.action == (Action::StopSessionKeepWorktreeAndRoute { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        })
    )
}

proof fn running_blocks_on_need_info_or_timeout_holds(op: Op, ev: Event, f: Facts)
    ensures running_blocks_on_need_info_or_timeout(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
