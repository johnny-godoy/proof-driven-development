// pdd-mutant: events/acting_step_skips_a_phase_number
// pdd-input: (Filter { phase: 0 }, Action::PushBranchStartCiAndReviewer)
// pdd-idea: Starting CI and the reviewer gives each its own number, so the filter jumps by two and the CI run's events become never given.
// pdd-why-wrong: "Push the branch, start CI and the reviewer" (F1: sources started by one step share the number)
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if action is PushBranchStartCiAndReviewer && filter.phase < u32::MAX - 1 { Some(Filter { phase: (filter.phase + 2) as u32 }) } else { spec_phase_after(filter, action) }
}
