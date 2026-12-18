// pdd-status: provisional
// pdd-sha256: 9a4b61f68cb84e21d23f6466f3101c9dcc7bf93269d48f54e9b7c2759f2ed29a
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table rows "Gating | A gate fails | Retries left | Ready | Attach the failure log to the next brief, with holdouts as a count only" and "Gating | A gate fails | No retries left | Blocked | Route the event: to the orchestrator on the first block of this operation, to a human on the second", and the sentence "Each retry starts a fresh session with the failure log" (a retry uses one from the budget); source/decision-0002-excerpt.md Q1 and Q17 ("The turn spends its retry budget in pdd.toml; the driver then asks for a split"); source/decision-0003.md Q4 and Q7 ("Yes. The driver routes the event and names a split as the first option") and the rows "A third or later block" and "Row 8 action" of the table "The machine after this decision"
// pdd-claim: When a gate fails on a Gating operation whatever the facts: with retries left, the operation goes back to Ready with one retry used and its block count kept, and the driver attaches the failure log to the next brief; with no retries left, it goes to Blocked with the retry count still 0, and the driver routes the event and asks for a split; the block routes to the orchestrator if the block count before the step is 0 and to the next questionnaire as a second block otherwise, and the block count goes up by one (it stays at 255, the largest value, since the count may not fall: a fall would send a later block to the orchestrator against Q4).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn failed_gate_retries_or_blocks(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Gating && ev == Event::GateFails) ==> (
        if op.retries_left > 0 {
            out.op.state == OpState::Ready
            && out.op.retries_left == op.retries_left - 1
            && out.op.blocks == op.blocks
            && out.action == Action::AttachFailureLogToNextBrief
        } else {
            out.op.state == OpState::Blocked
            && out.op.retries_left == 0
            && out.op.blocks == (if op.blocks < 255 { op.blocks + 1 } else { 255 })
            && out.action == (Action::RouteEventAndAskForSplit { target: (if op.blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) })
        }
    )
}

proof fn failed_gate_retries_or_blocks_holds(op: Op, ev: Event, f: Facts)
    ensures failed_gate_retries_or_blocks(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
