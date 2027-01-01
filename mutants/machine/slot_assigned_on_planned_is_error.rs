// pdd-mutant: machine/slot_assigned_on_planned_is_error
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::SlotAssigned, all_true())
// pdd-idea: A slot assigned to a Planned operation stops it as an error (the decision 0003 behavior).
// pdd-why-wrong: source/decision-0004.md, answer "Planned operations ignore unexpected events": "The event is ignored, as on a finished operation."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::SlotAssigned) => error(op),
        _ => spec_step(op, ev, f),
    }
}
