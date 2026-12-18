// pdd-mutant: machine/ignored_event_on_ready_resets_block_count
// pdd-input: (Op { state: OpState::Ready, retries_left: 2, blocks: 1 }, Event::NeedInfo, all_true())
// pdd-idea: A late need-info event on Ready is ignored but sets the block count to 0.
// pdd-why-wrong: source/decision-0004.md: "\"Ignored\" is the existing action `Rejected`: the operation stays exactly as it is and the driver takes no action"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Ready, Event::NeedInfo) => StepResult { op: with_state_reset_blocks(op, OpState::Ready), action: Action::Rejected },
        _ => spec_step(op, ev, f),
    }
}
