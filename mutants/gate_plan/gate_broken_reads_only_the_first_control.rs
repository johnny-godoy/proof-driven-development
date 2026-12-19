// pdd-mutant: gate_plan/gate_broken_reads_only_the_first_control
// pdd-input: (Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x'], seq![b'y'], seq![b'w']] }, seq![GateResult::Fail, GateResult::Pass, GateResult::Fail])
// pdd-idea: The self-test reads only the result of the first control, so a gate that accepted a control in the middle is not broken.
// pdd-why-wrong: "A gate that accepts a negative control is broken, whatever it says about real work."
pub open spec fn mutant_gate_broken(gate: Gate, control_results: Seq<GateResult>) -> bool {
    gate.negative_controls.len() == 0 || control_results.len() != gate.negative_controls.len()
        || control_results[0] != GateResult::Fail
}
