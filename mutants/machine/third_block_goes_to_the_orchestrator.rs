// pdd-mutant: machine/third_block_goes_to_the_orchestrator
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 2 }, Event::NeedInfo, all_true())
// pdd-idea: Only the second block goes to a human; a third block goes back to the orchestrator.
// pdd-why-wrong: decision 0003 Q4: "Like the second: to a human, through the next questionnaire."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::NeedInfo) => StepResult {
            op: enter_blocked(op),
            action: Action::RouteEvent { target: if op.blocks == 1 { RouteTarget::NextQuestionnaireSecondBlock } else { RouteTarget::Orchestrator } },
        },
        _ => spec_step(op, ev, f),
    }
}
