// pdd-mutant: machine/invalid_result_also_spends_a_retry
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::ResultFileWritten, all_false())
// pdd-idea: An invalid result file uses one retry as well as blocking the operation.
// pdd-why-wrong: method: "Each retry starts a fresh session with the failure log" (only a retry uses the budget); decision 0003 Q1: the error is "routed like a need-info event", which keeps the retry count.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::ResultFileWritten) => if !f.schema_valid && op.retries_left > 0 {
            StepResult { op: Op { state: OpState::Blocked, retries_left: (op.retries_left - 1) as u8, blocks: enter_blocked(op).blocks }, action: Action::RouteEvent { target: route_for(op.blocks) } }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
