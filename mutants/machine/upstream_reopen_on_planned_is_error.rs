// pdd-mutant: machine/upstream_reopen_on_planned_is_error
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" on a Planned operation stops it as an error, as on the other live states.
// pdd-why-wrong: source/decision-0004.md, answer "Planned operations ignore unexpected events": "The event is ignored ... Only \"all predecessors finished\" makes it ready"; item 2 lists only "Ready, Running, Gating or Blocked"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::UpstreamStatementReopens) => error(op),
        _ => spec_step(op, ev, f),
    }
}
