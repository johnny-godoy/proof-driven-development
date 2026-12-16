// pdd-mutant: machine/r03
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::ResultFileWritten, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: false, every_finding_disposed: true, repair_valid: true })
// pdd-idea: With an invalid result schema the operation stays Running but the driver pushes the branch and starts CI and the reviewer.
// pdd-why-wrong: Row "Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer", and "a `Stop` hook refuses to end a session without a valid one".
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Running && ev == Event::ResultFileWritten && !f.schema_valid {
        StepResult { op: op, action: Action::PushBranchStartCiAndReviewer }
    } else {
        spec_step(op, ev, f)
    }
}
