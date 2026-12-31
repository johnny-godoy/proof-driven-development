// pdd-mutant: machine/removal_resets_the_block_count
// pdd-input: (Op { state: OpState::Blocked, retries_left: 1, blocks: 2 }, Event::RepairRemovesNode, all_true())
// pdd-idea: Removing a Blocked node also resets its block count, as if the removal were a repair under Q3.
// pdd-why-wrong: method table: "Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree"; decision 0003 resets the count only on "Row 9, a valid repair" and "Row 10, a redo".
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::RepairRemovesNode) => StepResult { op: with_state_reset_blocks(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree },
        _ => spec_step(op, ev, f),
    }
}
