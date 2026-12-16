// pdd-mutant: machine/r09
// pdd-input: (Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::SlotAssigned, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A Blocked operation gets a slot and starts Running without an answer or repair.
// pdd-why-wrong: "Every failure path leads back to Ready through a retry, an answer or a repair"; row "Ready | The schedule assigns a slot | ... | Running" starts only from Ready.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Blocked && ev == Event::SlotAssigned && f.free_capacity {
        StepResult { op: with_state(op, OpState::Running), action: Action::CreateWorktreeAndStartSession }
    } else {
        spec_step(op, ev, f)
    }
}
