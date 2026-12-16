// pdd-mutant: machine/r08
// pdd-input: (Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 }, Event::AnswerOrRepairApplied, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A valid repair brings a Cancelled operation back to Ready.
// pdd-why-wrong: "any state can also end in Cancelled when a repair removes the node": Cancelled is an end; row "Blocked | Answer or repair applied | Repair valid | Ready" starts only from Blocked.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Cancelled && ev == Event::AnswerOrRepairApplied && f.repair_valid {
        StepResult { op: with_state(op, OpState::Ready), action: Action::Resolve }
    } else {
        spec_step(op, ev, f)
    }
}
