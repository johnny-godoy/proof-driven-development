// pdd-mutant: machine/r13
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 2 }, Event::NeedInfo, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: The third block of an operation routes back to the orchestrator as if it were a first block.
// pdd-why-wrong: OPEN: route_for, third and later blocks. The source names only the first and second block; the spec routes the third like the second.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Running && ev == Event::NeedInfo && op.blocks >= 2 {
        StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: RouteTarget::Orchestrator } }
    } else {
        spec_step(op, ev, f)
    }
}
