// pdd-mutant: events/blocked_at_largest_count_keeps_the_filter
// pdd-input: (Filter { phase: 8 }, op_in(OpState::Blocked, 0, 255), Tag { phase: 8 }, Event::AnswerOrRepairApplied, all_false())
// pdd-idea: A step that acts but leaves the operation as it was (Blocked at block count 255) keeps the filter, so the old block's answer stays live.
// pdd-why-wrong: "drops an event from an older session or CI run before it reaches the state machine" (G1: an error on Blocked opens a new block)
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if tag.phase == filter.phase && spec_step(op, ev, f).op == op { FilteredStep::Stepped { result: spec_step(op, ev, f), filter: filter } } else { spec_filtered_step(filter, op, tag, ev, f) }
}
