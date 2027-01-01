// pdd-mutant: machine/done_blocks_on_late_gate_failure
// pdd-input: (Op { state: OpState::Done, retries_left: 2, blocks: 0 }, Event::GateFails, all_true())
// pdd-idea: A late "a gate fails" on a Done operation sends it to Blocked under a literal Q1.
// pdd-why-wrong: decision 0003 C2: "An event other than \"an upstream statement reopens\" (row 10) or \"a repair removes the node\" (row 11) leaves it Done, with no action."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Done, Event::GateFails) => error(op),
        _ => spec_step(op, ev, f),
    }
}
