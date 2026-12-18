// pdd-mutant: machine/done_merges_again_on_repeated_pass
// pdd-input: (Op { state: OpState::Done, retries_left: 2, blocks: 0 }, Event::AllGatesPass, all_true())
// pdd-idea: A repeated "all gates pass" on a Done operation merges and releases successors again.
// pdd-why-wrong: decision 0003 C2: "A Done operation is already merged. An event other than ... leaves it Done, with no action."
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Done, Event::AllGatesPass) => StepResult { op: op, action: Action::MergeReleaseSuccessorsResolve },
        _ => spec_step(op, ev, f),
    }
}
