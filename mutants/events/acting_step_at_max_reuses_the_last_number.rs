// pdd-mutant: events/acting_step_at_max_reuses_the_last_number
// pdd-input: (Filter { phase: u32::MAX }, Action::CreateWorktreeAndStartSession)
// pdd-idea: At u32::MAX a step that acts keeps the last number, so the new session shares it with the older sources.
// pdd-why-wrong: "An event from an older session or CI run never reaches `step`" (F6: the core should refuse to give a number twice)
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if filter.phase == u32::MAX { Some(filter) } else { spec_phase_after(filter, action) }
}
