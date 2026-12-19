// pdd-status: provisional
// pdd-sha256: f60163d09665b29aeab5c3f3dae0f667979bc01d6903f737bf553856a4f07e3e
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "The deterministic parts": "| A gate | A gate file and at least one negative control | The gate self-test: the control must fail the gate |"
// pdd-claim: A gate with at least one negative control, one result for each control, and every result a fail, is not broken (depends on the reading that a gate is broken only for the reasons the source names: no control, or a control it did not reject).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn gate_is_not_broken_when_every_negative_control_failed_it(
    gate: Gate,
    control_results: Seq<GateResult>,
    out: bool,
) -> bool
    decreases control_results.len(),
{
    if gate.negative_controls.len() > 0 && control_results.len() == gate.negative_controls.len()
        && control_results[0] == GateResult::Fail {
        if control_results.len() == 1 {
            !out
        } else {
            gate_is_not_broken_when_every_negative_control_failed_it(
                Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
                control_results.drop_first(),
                out,
            )
        }
    } else {
        true
    }
}

proof fn gate_is_not_broken_when_every_negative_control_failed_it_holds(gate: Gate, control_results: Seq<GateResult>)
    ensures gate_is_not_broken_when_every_negative_control_failed_it(gate, control_results, spec_gate_broken(gate, control_results)),
{
    gate_is_not_broken_when_every_negative_control_failed_it_by_induction(gate, control_results);
}

proof fn gate_is_not_broken_when_every_negative_control_failed_it_by_induction(
    gate: Gate,
    control_results: Seq<GateResult>,
)
    ensures
        gate_is_not_broken_when_every_negative_control_failed_it(
            gate,
            control_results,
            spec_gate_broken(gate, control_results),
        ),
    decreases control_results.len(),
{
    if gate.negative_controls.len() > 0 && control_results.len() == gate.negative_controls.len()
        && control_results[0] == GateResult::Fail && control_results.len() > 1 {
        gate_is_not_broken_when_every_negative_control_failed_it_by_induction(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
        );
    }
}

} // verus!
