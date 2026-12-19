// pdd-status: frozen
// pdd-sha256: 651cc5ab3d62ba3acc55132c831cdec288fed6600b13cc4c506256c56990ddb5
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "A gate with no negative control, or with a control that it accepted, is broken" and decisions/0007-gate-plan.md, "A negative control that gives unknown leaves the gate broken: Yes." and "A negative control with no result leaves the gate broken: Yes."
// pdd-claim: A gate is broken when it has no negative control, when a control has no result, or when a control did not fail it (decision 0007: an unknown control result, and a missing or extra control result, make the gate broken).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn gate_is_broken_unless_every_negative_control_failed_it(
    gate: Gate,
    control_results: Seq<GateResult>,
    out: bool,
) -> bool
    decreases control_results.len(),
{
    if gate.negative_controls.len() == 0 || control_results.len() != gate.negative_controls.len()
        || control_results[0] != GateResult::Fail {
        out
    } else if control_results.len() == 1 {
        true
    } else {
        gate_is_broken_unless_every_negative_control_failed_it(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
            out,
        )
    }
}

proof fn gate_is_broken_unless_every_negative_control_failed_it_holds(gate: Gate, control_results: Seq<GateResult>)
    ensures gate_is_broken_unless_every_negative_control_failed_it(gate, control_results, spec_gate_broken(gate, control_results)),
{
    gate_is_broken_unless_every_negative_control_failed_it_by_induction(gate, control_results);
}

proof fn gate_is_broken_unless_every_negative_control_failed_it_by_induction(
    gate: Gate,
    control_results: Seq<GateResult>,
)
    ensures
        gate_is_broken_unless_every_negative_control_failed_it(
            gate,
            control_results,
            spec_gate_broken(gate, control_results),
        ),
    decreases control_results.len(),
{
    if gate.negative_controls.len() > 0 && control_results.len() == gate.negative_controls.len()
        && control_results[0] == GateResult::Fail && control_results.len() > 1 {
        gate_is_broken_unless_every_negative_control_failed_it_by_induction(
            Gate { negative_controls: gate.negative_controls.drop_first(), ..gate },
            control_results.drop_first(),
        );
    }
}

} // verus!
