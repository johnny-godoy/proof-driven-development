// pdd-mutant: machine/r19
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::NeedInfo, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A need-info event on the first block routes to the next questionnaire (a human) instead of the orchestrator.
// pdd-why-wrong: Row "Running | Need-info event": "to the orchestrator on the first block of this operation, to a human on the second".
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Running && ev == Event::NeedInfo {
        StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock } }
    } else {
        spec_step(op, ev, f)
    }
}
