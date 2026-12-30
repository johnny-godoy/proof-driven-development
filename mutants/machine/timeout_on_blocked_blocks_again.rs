// pdd-mutant: machine/timeout_on_blocked_blocks_again
// pdd-input: (Op { state: OpState::Blocked, retries_left: 2, blocks: 1 }, Event::TimeoutOrBudgetSpent, all_true())
// pdd-idea: A timeout on a Blocked operation is an error: the block count goes up and the event is routed again.
// pdd-why-wrong: source/decision-0004.md, answer "A blocked operation ignores its session's timeout": "A timeout on a stopped operation is ignored."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::TimeoutOrBudgetSpent) => error(op),
        _ => spec_step(op, ev, f),
    }
}
