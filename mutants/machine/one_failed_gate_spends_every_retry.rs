// pdd-mutant: machine/one_failed_gate_spends_every_retry
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::GateFails, all_true())
// pdd-idea: A failed gate with retries left uses up the whole budget at once.
// pdd-why-wrong: method: "Each retry starts a fresh session with the failure log" against "the number of retries" that pdd.toml sets: one retry uses one.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::GateFails) => if op.retries_left > 0 {
            StepResult { op: Op { state: OpState::Ready, retries_left: 0, blocks: op.blocks }, action: Action::AttachFailureLogToNextBrief }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
