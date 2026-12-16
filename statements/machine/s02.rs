// pdd-status: provisional
// pdd-sha256: 52657508cf8e68c60cf2e7057cf9da588042419d92ed8cda83879df417f71643
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Ready | The schedule assigns a slot | The position has free capacity | Running | Create the worktree, start a session with the brief"
// pdd-claim: When the schedule assigns a slot to a Ready operation, it becomes Running with both counters kept and the driver creates the worktree and starts a session if the position has free capacity, and otherwise the event is rejected and the operation stays as it is, counters included. The guard-false clause rests on "reading: a row applies only under its guard, and an event whose guard fails is rejected with the operation unchanged (state and both counters) and no driver action", with "Each retry starts a fresh session with the failure log" (only a retry uses the budget) and "If the same operation is blocked a second time" (only a block counts).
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
            out.op == op
            && out.action == Action::Rejected
        }
    )
}

proof fn s02_holds(op: Op, ev: Event, f: Facts)
    ensures s02(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
