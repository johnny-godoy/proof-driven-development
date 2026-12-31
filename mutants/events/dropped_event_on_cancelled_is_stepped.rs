// pdd-mutant: events/dropped_event_on_cancelled_is_stepped
// pdd-input: (Filter { phase: 4 }, op_in(OpState::Cancelled, 1, 0), Tag { phase: 0 }, Event::GateFails, all_true())
// pdd-idea: On a Cancelled operation an old event reaches step (it is ignored there anyway) instead of being dropped.
// pdd-why-wrong: "drops an event from an older session or CI run before it reaches the state machine"
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if op.state is Cancelled && tag.phase < filter.phase { FilteredStep::Stepped { result: spec_step(op, ev, f), filter: filter } } else { spec_filtered_step(filter, op, tag, ev, f) }
}
