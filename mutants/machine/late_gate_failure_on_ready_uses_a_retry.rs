// pdd-mutant: machine/late_gate_failure_on_ready_uses_a_retry
// pdd-input: (Op { state: OpState::Ready, retries_left: 2, blocks: 0 }, Event::GateFails, all_true())
// pdd-idea: A repeated "a gate fails" on Ready is ignored but still uses one retry.
// pdd-why-wrong: source/decision-0004.md, clarification "The test for a late or repeated event": "a second \"a gate fails\" from the same CI run arrives after the operation went back to Ready ... so the copy is ignored"; "Ignored": "the operation stays exactly as it is"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Ready, Event::GateFails) => StepResult { op: Op { state: OpState::Ready, retries_left: if op.retries_left > 0 { (op.retries_left - 1) as u8 } else { 0u8 }, blocks: op.blocks }, action: Action::Rejected },
        _ => spec_step(op, ev, f),
    }
}
