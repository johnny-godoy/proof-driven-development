// pdd-mutant: machine/timeout_does_not_stop_the_session
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::TimeoutOrBudgetSpent, all_true())
// pdd-idea: On a timeout the driver only routes the event and does not stop the session.
// pdd-why-wrong: method table: "Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for inspection, and route the event as above"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::TimeoutOrBudgetSpent) => StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: route_for(op.blocks) } },
        _ => spec_step(op, ev, f),
    }
}
