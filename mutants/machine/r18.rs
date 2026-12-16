// pdd-mutant: machine/r18
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::PredecessorFinished, Facts { all_predecessors_done: false, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A predecessor that finishes while others are still pending uses one retry of the waiting operation.
// pdd-why-wrong: "Each retry starts a fresh session with the failure log": only a retry uses the budget, and a finishing predecessor is not a retry.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Planned && ev == Event::PredecessorFinished && !f.all_predecessors_done && op.retries_left > 0 {
        StepResult { op: Op { state: OpState::Planned, retries_left: (op.retries_left - 1) as u8, blocks: op.blocks }, action: Action::Rejected }
    } else {
        spec_step(op, ev, f)
    }
}
