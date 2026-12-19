// pdd-mutant: gate_plan/verdict_passes_when_the_last_gate_has_no_run
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] }], seq![GateRun { name: seq![b'a'], result: GateResult::Pass, control_results: seq![GateResult::Fail] }])
// pdd-idea: When the runs end before the plan, the verdict is pass if every run so far passed.
// pdd-why-wrong: "a fail or a missing result gives fail"
pub open spec fn mutant_verdict(plan: Seq<Gate>, runs: Seq<GateRun>) -> Verdict
    decreases plan.len(),
{
    if plan.len() == 0 {
        Verdict::Fail
    } else if runs.len() == 0 {
        Verdict::Pass
    } else if runs[0].name != plan[0].name || runs[0].result != GateResult::Pass || spec_gate_broken(plan[0], runs[0].control_results) {
        Verdict::Fail
    } else if plan.len() == 1 {
        Verdict::Pass
    } else {
        mutant_verdict(plan.drop_first(), runs.drop_first())
    }
}
