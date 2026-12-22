// pdd-mutant: events/redo_restarts_phase_numbers_at_zero
// pdd-input: (Filter { phase: 6 }, Action::MarkWorkForRedo)
// pdd-idea: A redo resets the phase count to 0, so a number is given twice.
// pdd-why-wrong: OPEN: phase numbers never go back, not at a repair and not at a redo (F5, F6)
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if action is MarkWorkForRedo { Some(Filter { phase: 0 }) } else { spec_phase_after(filter, action) }
}
