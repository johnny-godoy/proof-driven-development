// pdd-mutant: machine/r16
// pdd-input: (Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 }, Event::RepairRemovesNode, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A second "repair removes the node" on a Cancelled operation is accepted and stops the session and deletes the worktree again.
// pdd-why-wrong: OPEN: row 11, "Any state" read as every state except Cancelled.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Cancelled && ev == Event::RepairRemovesNode {
        StepResult { op: op, action: Action::StopSessionDeleteWorktree }
    } else {
        spec_step(op, ev, f)
    }
}
