// pdd-mutant: gate_plan/plan_drops_a_negative_control_from_a_repeated_gate
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x'], seq![b'y']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x'], seq![b'y']] }], seq![b'p'])
// pdd-idea: When a gate that names the kind is in the input twice, the plan holds it once and, in the second place, a forged copy that has only its first negative control, so the self-test skips the other controls.
// pdd-why-wrong: "The plan for a kind holds exactly the gates whose `kinds` name it" and "require each one to be rejected"
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>> {
    if gates.len() == 2 && gates[0] == gates[1] && names_kind(gates[0].kinds, kind) && gates[0].negative_controls.len() > 1 {
        Some(seq![gates[0], Gate { negative_controls: seq![gates[0].negative_controls[0]], ..gates[0] }])
    } else {
        spec_plan(gates, kind)
    }
}
