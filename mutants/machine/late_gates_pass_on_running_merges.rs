// pdd-mutant: machine/late_gates_pass_on_running_merges
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::AllGatesPass, all_true())
// pdd-idea: A late "all gates pass" on a Running operation merges it and makes it Done.
// pdd-why-wrong: source/decision-0004.md, clarification "What still stops an operation": "Under the test it is ignored, because the operation can go from Gating back to Ready and then to Running, so the gate result can arrive late."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::AllGatesPass) => StepResult { op: with_state(op, OpState::Done), action: Action::MergeReleaseSuccessorsResolve },
        _ => spec_step(op, ev, f),
    }
}
