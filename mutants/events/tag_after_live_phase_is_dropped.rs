// pdd-mutant: events/tag_after_live_phase_is_dropped
// pdd-input: (Filter { phase: 3 }, op_in(OpState::Running, 2, 0), Tag { phase: 4 }, Event::ResultFileWritten, all_true())
// pdd-idea: A tag after the live phase is dropped silently instead of refused, hiding a driver fault.
// pdd-why-wrong: OPEN: a tag after the live phase is refused, not dropped (F7)
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if tag.phase > filter.phase { FilteredStep::Dropped } else { spec_filtered_step(filter, op, tag, ev, f) }
}
