// pdd-mutant: events/live_step_gets_wrong_result_right_filter
// pdd-input: (Filter { phase: 5 }, op_in(OpState::Gating, 2, 0), Tag { phase: 5 }, Event::GateFails, all_true())
// pdd-idea: A live gate failure gives the right new filter but leaves the retry count unchanged in the step result.
// pdd-why-wrong: "The driver drops an event from an older session or run, then calls `step` and does what the new state asks."
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    match spec_filtered_step(filter, op, tag, ev, f) {
        FilteredStep::Stepped { result, filter: nf } => FilteredStep::Stepped { result: StepResult { op: Op { state: result.op.state, retries_left: op.retries_left, blocks: result.op.blocks }, action: result.action }, filter: nf },
        o => o,
    }
}
