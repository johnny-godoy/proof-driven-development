// pdd-mutant: gate_plan/verdict_checks_only_the_last_gate_for_a_broken_self_test
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'c'], kinds: seq![seq![b'p']], cost_rank: 30, negative_controls: seq![seq![b'x']] }], seq![GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] }, GateRun { name: seq![b'b'], result: GateResult::Pass, control_results: seq![GateResult::Pass] }, GateRun { name: seq![b'c'], result: GateResult::Pass, control_results: seq![GateResult::Fail] }])
// pdd-idea: The verdict checks the self-test of the last gate of the plan only, so a broken gate in the middle of the plan passes.
// pdd-why-wrong: "a broken gate makes the verdict fail"
pub open spec fn mutant_verdict(plan: Seq<Gate>, runs: Seq<GateRun>) -> Verdict
    decreases plan.len(),
{
    if plan.len() == 0 {
        Verdict::Fail
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass {
        Verdict::Fail
    } else if plan.len() == 1 && spec_gate_broken(plan[0], runs[0].control_results) {
        Verdict::Fail
    } else if plan.len() == 1 {
        Verdict::Pass
    } else {
        mutant_verdict(plan.drop_first(), runs.drop_first())
    }
}
