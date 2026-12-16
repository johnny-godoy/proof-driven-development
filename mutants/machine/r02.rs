// pdd-mutant: machine/r02
// pdd-input: (Op { state: OpState::Ready, retries_left: 2, blocks: 0 }, Event::SlotAssigned, Facts { all_predecessors_done: true, free_capacity: false, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: With no free capacity the operation stays Ready but the driver still creates the worktree and starts a session.
// pdd-why-wrong: Row "Ready | The schedule assigns a slot | The position has free capacity | Running | Create the worktree, start a session with the brief": the action applies only under the guard "The position has free capacity".
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Ready && ev == Event::SlotAssigned && !f.free_capacity {
        StepResult { op: op, action: Action::CreateWorktreeAndStartSession }
    } else {
        spec_step(op, ev, f)
    }
}
