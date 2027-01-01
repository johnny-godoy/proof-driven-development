// pdd-mutant: gate_plan/verdict_passes_a_gate_with_no_negative_control
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: Seq::<Seq<u8>>::empty() }], seq![GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] }, GateRun { name: seq![b'b'], result: GateResult::Pass, control_results: Seq::<GateResult>::empty() }])
// pdd-idea: The verdict accepts a passing gate that has no negative control at all.
// pdd-why-wrong: "A gate with no negative control, or with a control that it accepted, is broken, and a broken gate makes the verdict fail"
pub open spec fn mutant_verdict(plan: Seq<Gate>, runs: Seq<GateRun>) -> Verdict
    decreases plan.len(),
{
    if plan.len() == 0 {
        Verdict::Fail
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass {
        Verdict::Fail
    } else if plan[0].negative_controls.len() > 0 && spec_gate_broken(plan[0], runs[0].control_results) {
        Verdict::Fail
    } else if plan.len() == 1 {
        Verdict::Pass
    } else {
        mutant_verdict(plan.drop_first(), runs.drop_first())
    }
}
