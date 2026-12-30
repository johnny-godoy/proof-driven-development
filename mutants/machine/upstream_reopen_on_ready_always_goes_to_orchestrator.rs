// pdd-mutant: machine/upstream_reopen_on_ready_always_goes_to_orchestrator
// pdd-input: (Op { state: OpState::Ready, retries_left: 2, blocks: 1 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" on Ready routes to the orchestrator even when it is the second block.
// pdd-why-wrong: decision-0003.md Q1 ("routed like a need-info event") and Q4 ("Like the second: to a human, through the next questionnaire"), kept by source/decision-0004.md table ("Error | The same")
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Ready, Event::UpstreamStatementReopens) => StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: RouteTarget::Orchestrator } },
        _ => spec_step(op, ev, f),
    }
}
