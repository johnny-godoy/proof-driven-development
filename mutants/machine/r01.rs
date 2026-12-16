// pdd-mutant: machine/r01
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::PredecessorFinished, Facts { all_predecessors_done: false, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: When not all predecessors are Done, the operation stays Planned but the driver still adds it to the solver's ready set.
// pdd-why-wrong: Row "Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set": the action belongs to the row, which applies only under the guard "All predecessors Done".
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Planned && ev == Event::PredecessorFinished && !f.all_predecessors_done {
        StepResult { op: op, action: Action::AddToReadySet }
    } else {
        spec_step(op, ev, f)
    }
}
