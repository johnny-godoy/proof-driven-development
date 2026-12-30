// pdd-mutant: events/refused_one_number_before_max
// pdd-input: (Filter { phase: (u32::MAX - 1) as u32 }, Action::AttachFailureLogToNextBrief)
// pdd-idea: The core refuses one number early, so the last number u32::MAX is never given.
// pdd-why-wrong: OPEN: phase numbers count up by one from 0 (the refusal is only for a number given twice, F6)
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if !(action is Rejected) && filter.phase == u32::MAX - 1 { None } else { spec_phase_after(filter, action) }
}
