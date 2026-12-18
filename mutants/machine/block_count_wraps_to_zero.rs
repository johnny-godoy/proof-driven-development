// pdd-mutant: machine/block_count_wraps_to_zero
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 255 }, Event::NeedInfo, all_true())
// pdd-idea: The block count wraps from 255 to 0, so the next block goes to the orchestrator.
// pdd-why-wrong: decision 0003 Q4: a third or later block goes "Like the second: to a human, through the next questionnaire"; only Q3 and Q6 reset the count.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::NeedInfo) => if op.blocks == 255 {
            StepResult { op: Op { state: OpState::Blocked, retries_left: op.retries_left, blocks: 0 }, action: Action::RouteEvent { target: route_for(op.blocks) } }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
