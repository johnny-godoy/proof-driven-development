// pdd-mutant: events/event_one_phase_older_reaches
// pdd-input: (Filter { phase: 6 }, op_in(OpState::Ready, 1, 0), Tag { phase: 5 }, Event::SlotAssigned, all_true())
// pdd-idea: An event tagged one phase below the live one is treated as live and reaches step.
// pdd-why-wrong: "drops an event from an older session or CI run before it reaches the state machine"
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if tag.phase + 1 == filter.phase { spec_filtered_step(filter, op, Tag { phase: filter.phase }, ev, f) } else { spec_filtered_step(filter, op, tag, ev, f) }
}
