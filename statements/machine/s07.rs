// pdd-status: provisional
// pdd-sha256: 5f8ac9b1fa1377c06a4bf52d31082d9608ed0f11d35c574021fe33f0f864f970
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table rows "Gating | A gate fails | Retries left | Ready | Attach the failure log to the next brief, with holdouts as a count only" and "Gating | A gate fails | No retries left | Blocked | Route the event: ...", with source/decision-0002-excerpt.md Q1 and Q17
// pdd-claim: When a gate fails on a Gating operation, it goes back to Ready with one retry used, its block count kept and the failure log attached to the next brief if retries are left, and otherwise goes to Blocked with one more block, asks for a split and routes to the orchestrator on the first block and to the next questionnaire as a second block on the second (this touches the OPEN reading that Q17 belongs to the no-retries row; third and later blocks and the count at 255 are OPEN and left free).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s07(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Gating && ev == Event::GateFails) ==> (
        if op.retries_left > 0 {
            out.op.state == OpState::Ready
            && out.op.retries_left == op.retries_left - 1
            && out.op.blocks == op.blocks
            && out.action == Action::AttachFailureLogToNextBrief
        } else {
            out.op.state == OpState::Blocked
            && out.op.retries_left == 0
            && (op.blocks < 255 ==> out.op.blocks == op.blocks + 1)
            && match out.action {
                Action::RouteEventAndAskForSplit { target } =>
                    (op.blocks == 0 ==> target == RouteTarget::Orchestrator)
                    && (op.blocks == 1 ==> target == RouteTarget::NextQuestionnaireSecondBlock),
                _ => false,
            }
        }
    )
}

proof fn s07_holds(op: Op, ev: Event, f: Facts)
    ensures s07(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
