// pdd-mutant: machine/invalid_repair_is_ignored
// pdd-input: (Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, all_false())
// pdd-idea: An invalid repair is rejected with the operation unchanged (the reading before decision 0003).
// pdd-why-wrong: decision 0003 table: "A guard fails (rows 2, 3, 6, 9) ... | Blocked, block count up by one, routed like need-info (Q1)"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid { spec_step(op, ev, f) } else { rejected(op) },
        _ => spec_step(op, ev, f),
    }
}
