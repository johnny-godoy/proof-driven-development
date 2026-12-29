// pdd-mutant: gate_plan/plan_checks_names_only_among_the_gates_of_the_kind
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'c']], cost_rank: 20, negative_controls: seq![seq![b'y']] }], seq![b'p'])
// pdd-idea: The plan rejects a repeated name only among the gates whose kinds name the kind, so two gate files named "a", one of kind proof and one of kind code, give a plan of kind proof that holds the first.
// pdd-why-wrong: decision 0007: "Names are unique across all gate files", and the core gives no plan for any kind when two gate files share a name.
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>> {
    if gates.len() == 2 && gates[0].name == gates[1].name && names_kind(gates[0].kinds, kind) != names_kind(
        gates[1].kinds,
        kind,
    ) {
        if names_kind(gates[0].kinds, kind) { Some(seq![gates[0]]) } else { Some(seq![gates[1]]) }
    } else {
        spec_plan(gates, kind)
    }
}
