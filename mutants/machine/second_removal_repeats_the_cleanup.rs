// pdd-mutant: machine/second_removal_repeats_the_cleanup
// pdd-input: (Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 }, Event::RepairRemovesNode, all_true())
// pdd-idea: A second removal of a Cancelled operation stops the session and deletes the worktree again.
// pdd-why-wrong: decision 0003 Q2: "Cancelled is final: no event leaves it. A second removal is rejected, with no action."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Cancelled, Event::RepairRemovesNode) => StepResult { op: op, action: Action::StopSessionDeleteWorktree },
        _ => spec_step(op, ev, f),
    }
}
