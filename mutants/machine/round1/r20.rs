// pdd-mutant: machine/r20
// pdd-input: (Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A valid answer or repair refills the retry budget to 255.
// pdd-why-wrong: OPEN: row 9, whether an applied answer or repair resets the retry count (and 255 is not the `pdd.toml` value in any case).
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied && f.repair_valid {
        StepResult { op: Op { state: OpState::Ready, retries_left: 255u8, blocks: op.blocks }, action: Action::Resolve }
    } else {
        spec_step(op, ev, f)
    }
}
