// pdd-mutant: events/removal_by_repair_is_never_dropped
// pdd-input: (Filter { phase: 4 }, op_in(OpState::Running, 2, 0), Tag { phase: 2 }, Event::RepairRemovesNode, all_true())
// pdd-idea: "A repair removes the node" is exempt from the filter, so an old orchestrator's removal cancels a new run.
// pdd-why-wrong: "drops an event from an older session or CI run before it reaches the state machine" (G4)
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if ev is RepairRemovesNode && tag.phase < filter.phase { spec_filtered_step(filter, op, Tag { phase: filter.phase }, ev, f) } else { spec_filtered_step(filter, op, tag, ev, f) }
}
