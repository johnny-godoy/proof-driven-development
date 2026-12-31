// pdd-mutant: machine/valid_repair_keeps_the_block_count
// pdd-input: (Op { state: OpState::Blocked, retries_left: 1, blocks: 2 }, Event::AnswerOrRepairApplied, all_true())
// pdd-idea: A valid repair keeps the block count, so the next block goes to a human again.
// pdd-why-wrong: decision 0003 Q3: "An applied answer or repair resets the block count to zero, so the next block goes to the orchestrator again."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid {
            StepResult { op: with_state(op, OpState::Ready), action: Action::Resolve }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
