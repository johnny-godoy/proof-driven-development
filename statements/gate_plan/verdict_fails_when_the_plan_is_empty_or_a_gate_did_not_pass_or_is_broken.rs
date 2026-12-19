// pdd-status: frozen
// pdd-sha256: 34be29c4f43a6de5983074c66cf9a9cfe6fa0d047569c1ec74f8728ce890b3dd
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "The verdict is pass only when every gate of the plan passed; a fail or a missing result gives fail" and decisions/0007-gate-plan.md, "A kind with no gate fails: Yes. An empty plan gives fail.", "An unknown result gives fail: Yes.", "A gate with no result, or with the result of another gate in its place, gives fail: Yes.", "A negative control that gives unknown leaves the gate broken: Yes." and "A negative control with no result leaves the gate broken: Yes."
// pdd-claim: When the plan is empty, or a gate of the plan has no run at its place with its name, or its run did not pass, or it is broken, the verdict is fail (decision 0007: an empty plan gives fail, an unknown result gives fail, a run that names another gate counts as a missing result, and a gate is broken also when a control result is unknown or missing).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(plan: Seq<Gate>, runs: Seq<GateRun>, out: Verdict) -> bool
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 {
        out == Verdict::Fail
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
        out == Verdict::Fail
    } else if runs[0].control_results.len() == 1 {
        if plan.len() == 1 {
            true
        } else {
            verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(plan.drop_first(), runs.drop_first(), out)
        }
    } else {
        verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(
            plan.update(0, Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] }),
            runs.update(0, GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] }),
            out,
        )
    }
}

proof fn verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken_holds(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(plan, runs, spec_verdict(plan, runs)),
{
    verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken_by_induction(plan, runs);
}

proof fn verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken_by_induction(plan: Seq<Gate>, runs: Seq<GateRun>)
    ensures verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken(plan, runs, spec_verdict(plan, runs)),
    decreases plan.len(), if runs.len() > 0 { runs[0].control_results.len() } else { 0 },
{
    if plan.len() == 0 {
    } else if runs.len() == 0 || runs[0].name != plan[0].name || runs[0].result != GateResult::Pass
        || plan[0].negative_controls.len() == 0
        || runs[0].control_results.len() != plan[0].negative_controls.len()
        || runs[0].control_results[0] != GateResult::Fail {
    } else if runs[0].control_results.len() == 1 {
        if plan.len() > 1 {
            verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken_by_induction(plan.drop_first(), runs.drop_first());
        }
    } else {
        let p2 = plan.update(0, Gate { negative_controls: plan[0].negative_controls.drop_first(), ..plan[0] });
        let r2 = runs.update(0, GateRun { control_results: runs[0].control_results.drop_first(), ..runs[0] });
        assert(p2.drop_first() =~= plan.drop_first());
        assert(r2.drop_first() =~= runs.drop_first());
        assert(spec_gate_broken(plan[0], runs[0].control_results) == spec_gate_broken(p2[0], r2[0].control_results));
        assert(spec_verdict(plan, runs) == spec_verdict(p2, r2));
        verdict_fails_when_the_plan_is_empty_or_a_gate_did_not_pass_or_is_broken_by_induction(p2, r2);
    }
}

} // verus!
