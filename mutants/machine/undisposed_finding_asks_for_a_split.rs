// pdd-mutant: machine/undisposed_finding_asks_for_a_split
// pdd-input: (Op { state: OpState::Gating, retries_left: 1, blocks: 0 }, Event::AllGatesPass, all_false())
// pdd-idea: An undisposed review finding sends the operation to Blocked and asks for a split, like row 8.
// pdd-why-wrong: decision 0003 Q1: "the operation goes to Blocked and the event is routed like a need-info event" (row 4: "Route the event"), not like row 8.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::AllGatesPass) => if f.every_finding_disposed { spec_step(op, ev, f) } else {
            StepResult { op: enter_blocked(op), action: Action::RouteEventAndAskForSplit { target: route_for(op.blocks) } }
        },
        _ => spec_step(op, ev, f),
    }
}
