// pdd-mutant: gate_plan/gate_not_broken_when_it_has_no_negative_control
// pdd-input: (Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: Seq::<Seq<u8>>::empty() }, Seq::<GateResult>::empty())
// pdd-idea: A gate with no negative control counts as not broken, because no control accepted it.
// pdd-why-wrong: "A gate with no negative control, or with a control that it accepted, is broken"
pub open spec fn mutant_gate_broken(gate: Gate, control_results: Seq<GateResult>) -> bool {
    if gate.negative_controls.len() == 0 { false } else { spec_gate_broken(gate, control_results) }
}
