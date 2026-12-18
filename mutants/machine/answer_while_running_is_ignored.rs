// pdd-mutant: machine/answer_while_running_is_ignored
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::AnswerOrRepairApplied, all_true())
// pdd-idea: An answer that arrives while the operation is Running is ignored instead of blocking it.
// pdd-why-wrong: decision 0003 table: "no row lists the event (except on Done and Cancelled) | ... | Blocked, block count up by one, routed like need-info (Q1)"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::AnswerOrRepairApplied) => rejected(op),
        _ => spec_step(op, ev, f),
    }
}
