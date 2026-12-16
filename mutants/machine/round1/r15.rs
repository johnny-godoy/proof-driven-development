// pdd-mutant: machine/r15
// pdd-input: (Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: false })
// pdd-idea: An invalid repair is rejected and the operation stays Blocked, but the driver still re-solves.
// pdd-why-wrong: Row "Blocked | Answer or repair applied | Repair valid | Ready | Re-solve", and "validates the repair, re-solves and dispatches": re-solve only after a valid repair.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Blocked && ev == Event::AnswerOrRepairApplied && !f.repair_valid {
        StepResult { op: op, action: Action::Resolve }
    } else {
        spec_step(op, ev, f)
    }
}
