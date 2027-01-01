// pdd-mutant: machine/planned_blocks_while_predecessors_are_pending
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::PredecessorFinished, Facts { all_predecessors_done: false, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: Row 1 with its guard false is treated as an error under a literal Q1: the operation goes to Blocked and the event is routed.
// pdd-why-wrong: decision 0003 C1: "When \"a predecessor finishes\" and not all predecessors are Done, the operation stays Planned and the driver does nothing."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::PredecessorFinished) => if f.all_predecessors_done { spec_step(op, ev, f) } else { error(op) },
        _ => spec_step(op, ev, f),
    }
}
