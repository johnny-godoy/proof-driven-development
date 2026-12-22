// pdd-mutant: events/ignored_step_opens_the_next_phase
// pdd-input: (Filter { phase: 3 }, Action::Rejected)
// pdd-idea: An ignored step opens a new phase, so the live sources' events (the real answer) drop.
// pdd-why-wrong: "Ignored means the operation stays exactly as it is and the driver does nothing."
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if action is Rejected && filter.phase < u32::MAX { Some(Filter { phase: (filter.phase + 1) as u32 }) } else { spec_phase_after(filter, action) }
}
