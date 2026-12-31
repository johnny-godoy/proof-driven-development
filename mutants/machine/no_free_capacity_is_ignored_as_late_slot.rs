// pdd-mutant: machine/no_free_capacity_is_ignored_as_late_slot
// pdd-input: (Op { state: OpState::Ready, retries_left: 2, blocks: 0 }, Event::SlotAssigned, all_false())
// pdd-idea: A slot assigned without free capacity is ignored instead of stopping the operation.
// pdd-why-wrong: source/decision-0004.md, clarification "What still stops an operation", item 1: "A failed check: no free capacity (Ready, \"the schedule assigns a slot\") ..."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Ready, Event::SlotAssigned) => if f.free_capacity { spec_step(op, ev, f) } else { rejected(op) },
        _ => spec_step(op, ev, f),
    }
}
