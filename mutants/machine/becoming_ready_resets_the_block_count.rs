// pdd-mutant: machine/becoming_ready_resets_the_block_count
// pdd-input: (Op { state: OpState::Planned, retries_left: 2, blocks: 1 }, Event::PredecessorFinished, all_true())
// pdd-idea: Becoming Ready from Planned resets the block count.
// pdd-why-wrong: decision 0003 resets the block count only on "Row 9, a valid repair" and "Row 10, a redo"; the method counts every block: "If the same operation is blocked a second time".
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::PredecessorFinished) => if f.all_predecessors_done {
            StepResult { op: with_state_reset_blocks(op, OpState::Ready), action: Action::AddToReadySet }
        } else { spec_step(op, ev, f) },
        _ => spec_step(op, ev, f),
    }
}
