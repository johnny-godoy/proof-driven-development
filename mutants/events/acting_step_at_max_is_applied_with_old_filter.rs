// pdd-mutant: events/acting_step_at_max_is_applied_with_old_filter
// pdd-input: (Filter { phase: u32::MAX }, op_in(OpState::Ready, 1, 0), Tag { phase: u32::MAX }, Event::SlotAssigned, all_true())
// pdd-idea: A step that acts at u32::MAX is applied and the filter stays, so the new session shares its number with older sources.
// pdd-why-wrong: "An event from an older session or CI run never reaches `step`" (F6)
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if tag.phase == filter.phase && filter.phase == u32::MAX { FilteredStep::Stepped { result: spec_step(op, ev, f), filter: filter } } else { spec_filtered_step(filter, op, tag, ev, f) }
}
