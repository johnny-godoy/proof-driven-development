// pdd-status: provisional
// pdd-sha256: 63f7db39fa5a372f6b048e3c29efcda2758f13b3c6fc19401b815dac37724976
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table rows "Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second" and "Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for inspection, and route the event as above", with source/decision-0002-excerpt.md Q1
// pdd-claim: A need-info event or a timeout or spent budget moves a Running operation to Blocked whatever the facts, keeps its retries, counts one more block, and routes the event (on a timeout it also stops the session and keeps the worktree) to the orchestrator on the first block and to the next questionnaire as a second block on the second (third and later blocks and the count at 255 are OPEN and left free).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s04(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Running && (ev == Event::NeedInfo || ev == Event::TimeoutOrBudgetSpent)) ==> (
        out.op.state == OpState::Blocked
        && out.op.retries_left == op.retries_left
        && (op.blocks < 255 ==> out.op.blocks == op.blocks + 1)
        && match out.action {
            Action::RouteEvent { target } =>
                ev == Event::NeedInfo
                && (op.blocks == 0 ==> target == RouteTarget::Orchestrator)
                && (op.blocks == 1 ==> target == RouteTarget::NextQuestionnaireSecondBlock),
            Action::StopSessionKeepWorktreeAndRoute { target } =>
                ev == Event::TimeoutOrBudgetSpent
                && (op.blocks == 0 ==> target == RouteTarget::Orchestrator)
                && (op.blocks == 1 ==> target == RouteTarget::NextQuestionnaireSecondBlock),
            _ => false,
        }
    )
}

proof fn s04_holds(op: Op, ev: Event, f: Facts)
    ensures s04(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
