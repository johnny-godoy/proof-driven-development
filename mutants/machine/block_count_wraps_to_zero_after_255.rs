// pdd-mutant: machine/block_count_wraps_to_zero_after_255
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 255 }, Event::NeedInfo, all_true())
// pdd-idea: At block count 255 a further block wraps the count to 0, so the next block goes to the orchestrator.
// pdd-why-wrong: source/decision-0004.md, answer "The count of stops ends at 255": "The count stays at 255."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::NeedInfo) => StepResult { op: Op { state: OpState::Blocked, retries_left: op.retries_left, blocks: if op.blocks < 255 { (op.blocks + 1) as u8 } else { 0u8 } }, action: Action::RouteEvent { target: route_for(op.blocks) } },
        _ => spec_step(op, ev, f),
    }
}
