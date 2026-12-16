// pdd-mutant: machine/r14
// pdd-input: (Op { state: OpState::Done, retries_left: 0, blocks: 1 }, Event::UpstreamStatementReopens, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A Done operation that is marked for redo comes back to Planned with its block count raised to 255.
// pdd-why-wrong: Row "Done | An upstream statement reopens | None | Planned | Mark the work for redo" gives no block; blocks count only "times this operation has entered Blocked" ("If the same operation is blocked a second time"). (Spec marks reset of counters OPEN, but raising them is not a reset.)
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Done && ev == Event::UpstreamStatementReopens {
        StepResult { op: Op { state: OpState::Planned, retries_left: op.retries_left, blocks: 255u8 }, action: Action::MarkWorkForRedo }
    } else {
        spec_step(op, ev, f)
    }
}
