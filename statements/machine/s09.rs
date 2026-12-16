// pdd-status: provisional
// pdd-sha256: 5a32aeec36329c923f34515d7d66fb8f907d5cab5d273bb750ee7ae9e70404b2
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Done | An upstream statement reopens | None | Planned | Mark the work for redo", and paragraph "Escalate after a fixed budget" ("If the same operation is blocked a second time")
// pdd-claim: When an upstream statement reopens, a Done operation goes back to Planned whatever the facts and the driver marks the work for redo without raising its block count, because the count holds only the times the operation entered Blocked (whether the counters reset is OPEN and left free).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s09(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Done && ev == Event::UpstreamStatementReopens) ==> (
        out.op.state == OpState::Planned
        && out.op.blocks <= op.blocks
        && out.action == Action::MarkWorkForRedo
    )
}

proof fn s09_holds(op: Op, ev: Event, f: Facts)
    ensures s09(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
