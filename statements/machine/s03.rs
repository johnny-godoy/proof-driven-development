// pdd-status: provisional
// pdd-sha256: df1e611f084292f306cbfc9d80efeac4392caf9b3abedb42b5b61fc922af3f2a
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer"
// pdd-claim: When a Running operation writes its result file, it becomes Gating with both counters kept and the driver pushes the branch and starts CI and the reviewer if the schema is valid, and otherwise the event is rejected and the operation stays as it is, counters included. The guard-false clause rests on "reading: a row applies only under its guard, and an event whose guard fails is rejected with the operation unchanged (state and both counters) and no driver action", with "Each retry starts a fresh session with the failure log" (only a retry uses the budget) and "If the same operation is blocked a second time" (only a block counts).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s03(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Running && ev == Event::ResultFileWritten) ==> (
        if f.schema_valid {
            out.op.state == OpState::Gating
            && out.op.retries_left == op.retries_left
            && out.op.blocks == op.blocks
            && out.action == Action::PushBranchStartCiAndReviewer
        } else {
            out.op == op
            && out.action == Action::Rejected
        }
    )
}

proof fn s03_holds(op: Op, ev: Event, f: Facts)
    ensures s03(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
