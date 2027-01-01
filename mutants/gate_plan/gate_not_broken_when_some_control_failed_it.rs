// pdd-mutant: gate_plan/gate_not_broken_when_some_control_failed_it
// pdd-input: (Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x'], seq![b'y']] }, seq![GateResult::Pass, GateResult::Fail])
// pdd-idea: A gate is not broken when at least one of its controls failed it, even if another control passed it.
// pdd-why-wrong: "Run them through the gates on every change of the gates, and require each one to be rejected."
pub open spec fn mutant_gate_broken(gate: Gate, control_results: Seq<GateResult>) -> bool {
    if gate.negative_controls.len() == 2 && control_results.len() == 2
        && (control_results[0] == GateResult::Fail || control_results[1] == GateResult::Fail) {
        false
    } else {
        spec_gate_broken(gate, control_results)
    }
}
