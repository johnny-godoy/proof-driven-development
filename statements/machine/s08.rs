// pdd-status: provisional
// pdd-sha256: 54ba167ccff4ece295d1249e47a37c37dd7c497c698ae656cf16b33321eb75cf
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Blocked | Answer or repair applied | Repair valid | Ready | Re-solve", the sentence "validates the repair, re-solves and dispatches", and paragraph "Escalate after a fixed budget" ("If the same operation is blocked a second time, the driver asks a human directly")
// pdd-claim: When an answer or repair is applied to a Blocked operation, it becomes Ready and the driver re-solves if the repair is valid, with its block count kept, and otherwise the event is rejected and the operation stays as it is, counters included, with no re-solve (whether the retry count resets is OPEN and left free; the block count may not reset, because "If the same operation is blocked a second time, the driver asks a human directly"). The guard-false clause rests on "reading: a row applies only under its guard, and an event whose guard fails is rejected with the operation unchanged (state and both counters) and no driver action", with "Each retry starts a fresh session with the failure log" (only a retry uses the budget) and "If the same operation is blocked a second time" (only a block counts).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s08(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied) ==> (
        if f.repair_valid {
            out.op.state == OpState::Ready
            && out.op.blocks == op.blocks
            && out.action == Action::Resolve
        } else {
            out.op == op
            && out.action == Action::Rejected
        }
    )
}

proof fn s08_holds(op: Op, ev: Event, f: Facts)
    ensures s08(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
