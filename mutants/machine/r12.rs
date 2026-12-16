// pdd-mutant: machine/r12
// pdd-input: (Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A valid answer or repair resets the block count to 0, so the next block of the same operation goes to the orchestrator again instead of a human.
// pdd-why-wrong: "If the same operation is blocked a second time, the driver asks a human directly" (the spec marks counter reset on row 9 OPEN, but resetting the block count defeats this sentence).
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied && f.repair_valid {
        StepResult { op: Op { state: OpState::Ready, retries_left: op.retries_left, blocks: 0u8 }, action: Action::Resolve }
    } else {
        spec_step(op, ev, f)
    }
}
