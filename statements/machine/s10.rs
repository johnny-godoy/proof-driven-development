// pdd-status: provisional
// pdd-sha256: e6aeed67d6faa5539bb2d87c42bfa67f4c1d39778b404b17289cfc5a135ed735
// pdd-method-commit: 7836f0ca3d4d955d48b8042a19309c182eb93c96
// pdd-stale: false
// pdd-source: source/method-excerpt.md, table row "Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree" and the sentence "any state can also end in Cancelled when a repair removes the node"; source/decision-0003.md Q2 ("Cancelled is final: no event leaves it") and C2 (row 11 applies to Done) for the scope "every state except Cancelled"; counters kept: the method-excerpt sentences "Each retry starts a fresh session with the failure log" (only a retry uses the budget) and "If the same operation is blocked a second time" (only a block counts), which decision 0003 changes only for rows 9 and 10
// pdd-claim: When a repair removes the node of an operation in any state except Cancelled, the operation becomes Cancelled whatever the facts, with both counters kept, and the driver stops the session and deletes the worktree.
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
