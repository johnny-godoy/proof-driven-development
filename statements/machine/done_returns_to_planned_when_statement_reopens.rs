// pdd-status: provisional
// pdd-sha256: 04039a6ad4dbb730a6f008b37bc4878c8ae693e5d251734ba941cf3770cbdcd1
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Done | An upstream statement reopens | None | Planned | Mark the work for redo"; source/decision-0003.md Q6 ("Block count reset"), C3 ("On a redo (Done to Planned), only the block count goes to zero. The retry count is kept") and the row "Row 10, a redo | ... | Block count to zero, retry count kept (Q6, C3)"
// pdd-claim: When an upstream statement reopens, a Done operation goes back to Planned whatever the facts, with its block count set to 0 and its retry count kept, and the driver marks the work for redo.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn done_returns_to_planned_when_statement_reopens(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Done && ev == Event::UpstreamStatementReopens) ==> (
        out.op.state == OpState::Planned
        && out.op.retries_left == op.retries_left
        && out.op.blocks == 0
        && out.action == Action::MarkWorkForRedo
    )
}

proof fn done_returns_to_planned_when_statement_reopens_holds(op: Op, ev: Event, f: Facts)
    ensures done_returns_to_planned_when_statement_reopens(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
