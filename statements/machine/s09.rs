// pdd-status: provisional
// pdd-sha256: 064e839def87e2174c8707ecda1e4f53d44ea8e16360fec379570bcd34fee127
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Done | An upstream statement reopens | None | Planned | Mark the work for redo"; source/decision-0003.md Q6 ("Block count reset"), C3 ("On a redo (Done to Planned), only the block count goes to zero. The retry count is kept") and the row "Row 10, a redo | ... | Block count to zero, retry count kept (Q6, C3)"
// pdd-claim: When an upstream statement reopens, a Done operation goes back to Planned whatever the facts, with its block count set to 0 and its retry count kept, and the driver marks the work for redo.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s09(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Done && ev == Event::UpstreamStatementReopens) ==> (
        out.op.state == OpState::Planned
        && out.op.retries_left == op.retries_left
        && out.op.blocks == 0
        && out.action == Action::MarkWorkForRedo
    )
}

proof fn s09_holds(op: Op, ev: Event, f: Facts)
    ensures s09(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
