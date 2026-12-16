// pdd-mutant: machine/r11
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::SlotAssigned, Facts { all_predecessors_done: false, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A Planned operation whose predecessors are not Done gets a slot and starts Running, skipping Ready.
// pdd-why-wrong: Row "Planned | A predecessor finishes | All predecessors Done | Ready" is the only way out of Planned (besides Cancelled), and "Ready | The schedule assigns a slot" starts only from Ready.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Planned && ev == Event::SlotAssigned && f.free_capacity {
        StepResult { op: with_state(op, OpState::Running), action: Action::CreateWorktreeAndStartSession }
    } else {
        spec_step(op, ev, f)
    }
}
