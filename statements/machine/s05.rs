// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for inspection, and route the event as above", with source/decision-0002-excerpt.md Q1
// pdd-claim: A timeout or spent budget moves a Running operation to Blocked whatever the facts, keeps its retries, counts one more block, stops the session, keeps the worktree, and routes to the orchestrator on the first block and to the next questionnaire as a second block on the second (third and later blocks and the count at 255 are OPEN and left free).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s05(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Running && ev == Event::TimeoutOrBudgetSpent) ==> (
        out.op.state == OpState::Blocked
        && out.op.retries_left == op.retries_left
        && (op.blocks < 255 ==> out.op.blocks == op.blocks + 1)
        && match out.action {
            Action::StopSessionKeepWorktreeAndRoute { target } =>
                (op.blocks == 0 ==> target == RouteTarget::Orchestrator)
                && (op.blocks == 1 ==> target == RouteTarget::NextQuestionnaireSecondBlock),
            _ => false,
        }
    )
}

proof fn s05_holds(op: Op, ev: Event, f: Facts)
    ensures s05(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
