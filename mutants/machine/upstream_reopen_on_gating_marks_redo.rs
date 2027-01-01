// pdd-mutant: machine/upstream_reopen_on_gating_marks_redo
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 1 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" on a Gating operation sends it back to Planned for a redo, as on Done.
// pdd-why-wrong: source/decision-0004.md, table: "\"An upstream statement reopens\" on Ready, Running, Gating or Blocked | Error | The same"; decision-0003.md Q1: "the operation goes to Blocked and the event is routed like a need-info event"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::UpstreamStatementReopens) => StepResult { op: with_state_reset_blocks(op, OpState::Planned), action: Action::MarkWorkForRedo },
        _ => spec_step(op, ev, f),
    }
}
