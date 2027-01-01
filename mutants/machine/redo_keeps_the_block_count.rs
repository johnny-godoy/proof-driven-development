// pdd-mutant: machine/redo_keeps_the_block_count
// pdd-input: (Op { state: OpState::Done, retries_left: 1, blocks: 1 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: A redo keeps the block count.
// pdd-why-wrong: decision 0003 Q6: "Block count reset"; C3: "On a redo (Done to Planned), only the block count goes to zero."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult { op: with_state(op, OpState::Planned), action: Action::MarkWorkForRedo },
        _ => spec_step(op, ev, f),
    }
}
