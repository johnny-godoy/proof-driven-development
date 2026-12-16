// pdd-status: provisional
// pdd-sha256: 3a6e3b2d8c1af691dcf166dc9c95d1b78d3a46ce5fbc12586c96cbbc28f029cf
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree", with the sentence "any state can also end in Cancelled when a repair removes the node"
// pdd-claim: When a repair removes the node of an operation that is not already Cancelled, it becomes Cancelled whatever the facts, with both counters kept, and the driver stops the session and deletes the worktree (a second cancel from Cancelled is OPEN and left free).
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn s10(op: Op, ev: Event, f: Facts, out: StepResult) -> bool {
    (ev == Event::RepairRemovesNode && op.state != OpState::Cancelled) ==> (
        out.op.state == OpState::Cancelled
        && out.op.retries_left == op.retries_left
        && out.op.blocks == op.blocks
        && out.action == Action::StopSessionDeleteWorktree
    )
}

proof fn s10_holds(op: Op, ev: Event, f: Facts)
    ensures s10(op, ev, f, spec_step(op, ev, f)),
{
}

} // verus!
