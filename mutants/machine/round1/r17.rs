// pdd-mutant: machine/r17
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::NeedInfo, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A need-info event during Gating blocks the operation and routes it, although the session has already ended.
// pdd-why-wrong: Row "Running | Need-info event | None | Blocked" starts only from Running; Gating leaves only by "All gates pass" or "A gate fails" (or Cancelled).
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Gating && ev == Event::NeedInfo {
        StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: route_for(op.blocks) } }
    } else {
        spec_step(op, ev, f)
    }
}
