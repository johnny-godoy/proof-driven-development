// pdd-mutant: machine/upstream_reopen_on_cancelled_marks_redo
// pdd-input: (Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" brings a Cancelled operation back to Planned for a redo.
// pdd-why-wrong: decision-0003.md Q2: "Cancelled is final: no event leaves it"; source/decision-0004.md table: "Done, Cancelled, and row 1 with its check false | Ignored | The same"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Cancelled, Event::UpstreamStatementReopens) => StepResult { op: with_state_reset_blocks(op, OpState::Planned), action: Action::MarkWorkForRedo },
        _ => spec_step(op, ev, f),
    }
}
