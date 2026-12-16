// pdd-mutant: machine/r07
// pdd-input: (Op { state: OpState::Ready, retries_left: 2, blocks: 0 }, Event::AllGatesPass, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: A Ready operation that never ran goes straight to Done and is merged when an "All gates pass" event arrives.
// pdd-why-wrong: Diagram caption "An operation reaches Done only through the gates"; the only row into Done starts from Gating ("Gating | All gates pass | ... | Done").
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    if op.state == OpState::Ready && ev == Event::AllGatesPass {
        StepResult { op: with_state(op, OpState::Done), action: Action::MergeReleaseSuccessorsResolve }
    } else {
        spec_step(op, ev, f)
    }
}
