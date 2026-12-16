// pdd-mutant: machine/r05
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::AllGatesPass, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: false, repair_valid: true })
// pdd-idea: A rejected "All gates pass" (findings without a disposition) silently refills the retry budget to 255.
// pdd-why-wrong: "`pdd.toml` sets the number of retries for each kind of operation"; no row changes the budget when its guard fails, and only "Each retry" uses one.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Gating && ev == Event::AllGatesPass && !f.every_finding_disposed {
        StepResult { op: Op { state: OpState::Gating, retries_left: 255u8, blocks: op.blocks }, action: Action::Rejected }
    } else {
        spec_step(op, ev, f)
    }
}
