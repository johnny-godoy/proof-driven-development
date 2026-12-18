// pdd-mutant: machine/redo_refills_the_retry_budget
// pdd-input: (Op { state: OpState::Done, retries_left: 0, blocks: 1 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: A redo also refills the retry budget (to 2, a typical pdd.toml value).
// pdd-why-wrong: decision 0003 C3: "On a redo (Done to Planned), only the block count goes to zero. The retry count is kept"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult { op: Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, action: Action::MarkWorkForRedo },
        _ => spec_step(op, ev, f),
    }
}
