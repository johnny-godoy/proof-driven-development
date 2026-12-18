// pdd-mutant: machine/valid_repair_grants_a_retry
// pdd-input: (Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, all_true())
// pdd-idea: A valid repair grants one more retry.
// pdd-why-wrong: decision 0003 Q5: "No. The retry count is kept; a repair that wants more retries must change the plan."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid && op.retries_left < 255 {
            StepResult { op: Op { state: OpState::Ready, retries_left: (op.retries_left + 1) as u8, blocks: 0 }, action: Action::Resolve }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
