// pdd-mutant: events/ignored_step_at_max_is_refused
// pdd-input: (Filter { phase: u32::MAX }, Action::Rejected)
// pdd-idea: An ignored step at phase u32::MAX gets no filter, as if it needed a new number.
// pdd-why-wrong: "Ignored means the operation stays exactly as it is and the driver does nothing."
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if action is Rejected && filter.phase == u32::MAX { None } else { spec_phase_after(filter, action) }
}
