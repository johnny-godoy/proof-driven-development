// pdd-mutant: machine/gates_pass_on_planned_makes_it_ready
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::AllGatesPass, all_true())
// pdd-idea: A stray "all gates pass" on a Planned operation makes it Ready and adds it to the ready set.
// pdd-why-wrong: source/decision-0004.md, answer "Planned operations ignore unexpected events": "Only \"all predecessors finished\" makes it ready."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::AllGatesPass) => StepResult { op: with_state(op, OpState::Ready), action: Action::AddToReadySet },
        _ => spec_step(op, ev, f),
    }
}
