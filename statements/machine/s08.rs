// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Blocked | Answer or repair applied | Repair valid | Ready | Re-solve"
// pdd-claim: When an answer or repair is applied to a Blocked operation, it becomes Ready and the driver re-solves if the repair is valid, and otherwise it stays Blocked (whether the counters reset is OPEN and left free).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s08(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied) ==> (
        if f.repair_valid {
            out.op.state == OpState::Ready
            && out.action == Action::Resolve
        } else {
            out.op.state == OpState::Blocked
        }
    )
}

proof fn s08_holds(op: Op, ev: Event, f: Facts)
    ensures s08(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
