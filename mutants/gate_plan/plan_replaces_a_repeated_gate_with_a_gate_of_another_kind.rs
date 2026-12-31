// pdd-mutant: gate_plan/plan_replaces_a_repeated_gate_with_a_gate_of_another_kind
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'z'], kinds: seq![seq![b'c']], cost_rank: 20, negative_controls: seq![seq![b'x']] }], seq![b'p'])
// pdd-idea: When the first two gates are equal and name the kind, the plan holds that gate once and puts in its second place a gate of another kind from the input.
// pdd-why-wrong: "The plan for a kind holds exactly the gates whose `kinds` name it, each once, ordered by `cost_rank`"
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>> {
    if gates.len() == 3 && gates[0] == gates[1] && names_kind(gates[0].kinds, kind) && !names_kind(gates[2].kinds, kind) {
        Some(insert_by_cost_rank(seq![gates[0]], gates[2]))
    } else {
        spec_plan(gates, kind)
    }
}
