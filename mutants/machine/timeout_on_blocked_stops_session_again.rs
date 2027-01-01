// pdd-mutant: machine/timeout_on_blocked_stops_session_again
// pdd-input: (Op { state: OpState::Blocked, retries_left: 2, blocks: 1 }, Event::TimeoutOrBudgetSpent, all_true())
// pdd-idea: A timeout on a Blocked operation leaves it unchanged but the driver stops the session and routes the event again.
// pdd-why-wrong: source/decision-0004.md: "\"Ignored\" is the existing action `Rejected`: the operation stays exactly as it is and the driver takes no action"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Blocked, Event::TimeoutOrBudgetSpent) => StepResult { op: op, action: Action::StopSessionKeepWorktreeAndRoute { target: route_for(op.blocks) } },
        _ => spec_step(op, ev, f),
    }
}
