// pdd-mutant: machine/upstream_reopen_on_running_is_ignored
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" on a Running operation is ignored as a late event.
// pdd-why-wrong: source/decision-0004.md, clarification "What still stops an operation", item 2: "\"An upstream statement reopens\" on an operation that is Ready, Running, Gating or Blocked ... The operation stops"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::UpstreamStatementReopens) => rejected(op),
        _ => spec_step(op, ev, f),
    }
}
