// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer"
// pdd-claim: When a Running operation writes its result file, it becomes Gating with both counters kept and the driver pushes the branch and starts CI and the reviewer if the schema is valid, and otherwise it stays Running.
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
            out.op.state == OpState::Running
        }
    )
}

proof fn s03_holds(op: Op, ev: Event, f: Facts)
    ensures s03(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
