// pdd-mutant: events/ignored_event_at_max_is_refused
// pdd-input: (Filter { phase: u32::MAX }, op_in(OpState::Blocked, 1, 1), Tag { phase: u32::MAX }, Event::TimeoutOrBudgetSpent, all_true())
// pdd-idea: At u32::MAX every live event is refused with no next number, also one the machine ignores.
// pdd-why-wrong: "Ignored means the operation stays exactly as it is and the driver does nothing."
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if tag.phase == filter.phase && filter.phase == u32::MAX { FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber } } else { spec_filtered_step(filter, op, tag, ev, f) }
}
