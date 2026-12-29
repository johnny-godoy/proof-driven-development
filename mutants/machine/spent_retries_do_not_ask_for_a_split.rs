// pdd-mutant: machine/spent_retries_do_not_ask_for_a_split
// pdd-input: (Op { state: OpState::Gating, retries_left: 0, blocks: 0 }, Event::GateFails, all_true())
// pdd-idea: With no retries left the driver routes the event but does not ask for a split.
// pdd-why-wrong: decision 0002 Q17: "the driver then asks for a split"; decision 0003 Q7: "The driver routes the event and names a split as the first option"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::GateFails) => if op.retries_left == 0 {
            StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: route_for(op.blocks) } }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
