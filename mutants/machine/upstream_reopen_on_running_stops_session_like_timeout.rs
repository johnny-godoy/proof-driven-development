// pdd-mutant: machine/upstream_reopen_on_running_stops_session_like_timeout
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::UpstreamStatementReopens, all_true())
// pdd-idea: "An upstream statement reopens" on a Running operation blocks it with the timeout action (stop the session, keep the worktree) instead of the need-info action.
// pdd-why-wrong: decision-0003.md Q1, kept by source/decision-0004.md ("The same"): "the event is routed like a need-info event"; method row "Running | Need-info event | None | Blocked | Route the event ..."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::UpstreamStatementReopens) => StepResult { op: enter_blocked(op), action: Action::StopSessionKeepWorktreeAndRoute { target: route_for(op.blocks) } },
        _ => spec_step(op, ev, f),
    }
}
