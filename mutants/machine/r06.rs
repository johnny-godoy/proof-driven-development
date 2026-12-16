// pdd-mutant: machine/r06
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 1 }, Event::ResultFileWritten, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: false, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A rejected result file (invalid schema) resets the block count to 0, so the next block goes to the orchestrator instead of a human.
// pdd-why-wrong: "If the same operation is blocked a second time, the driver asks a human directly"; an invalid result file is not an answer or repair and must not forget an earlier block.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Running && ev == Event::ResultFileWritten && !f.schema_valid {
        StepResult { op: Op { state: OpState::Running, retries_left: op.retries_left, blocks: 0u8 }, action: Action::Rejected }
    } else {
        spec_step(op, ev, f)
    }
}
