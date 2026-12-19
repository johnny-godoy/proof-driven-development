// pdd-status: provisional
// pdd-sha256: b0a4498ce6b823b101cfeb86f870426bd90f7aef5539f99a8998493a2898d6ff
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "The verdict is pass only when every gate of the plan passed; a fail or a missing result gives fail"
// pdd-claim: When each gate of the plan has, at its place in the runs, a run with its name that passed and a self-test in which each of its negative controls failed it, the verdict is pass (depends on the open choice: an empty plan gives pass).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(plan: Seq<Gate>, runs: Seq<GateRun>, out: Verdict) -> bool
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 {
        out == Verdict::Pass
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
        true
    } else if runs[0].control_results.len() == 1 {
        verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(plan.drop_first(), runs.drop_first(), out)
    } else {
        verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(
            plan.update(0, Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] }),
            runs.update(0, GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] }),
            out,
        )
    }
}

proof fn verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken_holds(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(plan, runs, spec_verdict(plan, runs)),
{
    verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken_by_induction(plan, runs);
}

proof fn verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken_by_induction(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken(plan, runs, spec_verdict(plan, runs)),
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 {
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
    } else if runs[0].control_results.len() == 1 {
        verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken_by_induction(plan.drop_first(), runs.drop_first());
    } else {
        let p2 = plan.update(0, Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] });
        let r2 = runs.update(0, GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] });
        assert(p2.drop_first() =~= plan.drop_first());
        assert(r2.drop_first() =~= runs.drop_first());
        assert(spec_gate_broken(plan[0], runs[0].control_results) == spec_gate_broken(p2[0], r2[0].control_results));
        assert(spec_verdict(plan, runs) == spec_verdict(p2, r2));
        verdict_passes_when_every_gate_of_the_plan_passed_and_is_not_broken_by_induction(p2, r2);
    }
}

} // verus!
