// pdd-status: red
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Ready | The schedule assigns a slot | The position has free capacity | Running | Create the worktree, start a session with the brief"
// pdd-claim: When the schedule assigns a slot to a Ready operation, it becomes Running with both counters kept and the driver creates the worktree and starts a session if the position has free capacity, and otherwise it stays Ready.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s02(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (op.state == OpState::Ready && ev == Event::SlotAssigned) ==> (
        if f.free_capacity {
            out.op.state == OpState::Running
            && out.op.retries_left == op.retries_left
            && out.op.blocks == op.blocks
            && out.action == Action::CreateWorktreeAndStartSession
        } else {
            out.op.state == OpState::Ready
        }
    )
}

proof fn s02_holds(op: Op, ev: Event, f: Facts)
    ensures s02(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
