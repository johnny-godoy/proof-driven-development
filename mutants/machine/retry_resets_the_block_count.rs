// pdd-mutant: machine/retry_resets_the_block_count
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 1 }, Event::GateFails, all_true())
// pdd-idea: A retry after a failed gate resets the block count to zero.
// pdd-why-wrong: method: "If the same operation is blocked a second time, the driver asks a human directly"; decision 0003 resets the count only on a repair (Q3) or a redo (Q6), not on a retry.
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::GateFails) => if op.retries_left > 0 {
            StepResult { op: Op { state: OpState::Ready, retries_left: (op.retries_left - 1) as u8, blocks: 0 }, action: Action::AttachFailureLogToNextBrief }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
