// pdd-mutant: machine/upstream_reopen_on_blocked_keeps_block_count
// pdd-input: (Op { state: OpState::Blocked, retries_left: 2, blocks: 1 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" on a Blocked operation is routed but does not raise the block count, since the operation is already stopped.
// pdd-why-wrong: source/decision-0004.md, table: "\"An upstream statement reopens\" on Ready, Running, Gating or Blocked | Error | The same"; decision-0003.md table: "Blocked, block count up by one, routed like need-info (Q1)"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::UpstreamStatementReopens) => StepResult { op: op, action: Action::RouteEvent { target: route_for(op.blocks) } },
        _ => spec_step(op, ev, f),
    }
}
