// pdd-mutant: machine/invalid_repair_on_blocked_is_ignored
// pdd-input: (Op { state: OpState::Blocked, retries_left: 2, blocks: 1 }, Event::AnswerOrRepairApplied, all_false())
// pdd-idea: An invalid repair on a Blocked operation is ignored, since the operation is already stopped.
// pdd-why-wrong: source/decision-0004.md, clarification "What still stops an operation", item 1: "... or an invalid repair (Blocked, \"answer or repair applied\")"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid { spec_step(op, ev, f) } else { rejected(op) },
        _ => spec_step(op, ev, f),
    }
}
