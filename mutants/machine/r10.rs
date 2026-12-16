// pdd-mutant: machine/r10
// pdd-input: (Op { state: OpState::Done, retries_left: 2, blocks: 0 }, Event::GateFails, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A late "A gate fails" event on a Done operation sends it back to Ready with a retry used.
// pdd-why-wrong: The only row that leaves Done is "Done | An upstream statement reopens | None | Planned | Mark the work for redo"; "A gate fails" rows start from Gating.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Done && ev == Event::GateFails && op.retries_left > 0 {
        StepResult { op: Op { state: OpState::Ready, retries_left: (op.retries_left - 1) as u8, blocks: op.blocks }, action: Action::AttachFailureLogToNextBrief }
    } else {
        spec_step(op, ev, f)
    }
}
