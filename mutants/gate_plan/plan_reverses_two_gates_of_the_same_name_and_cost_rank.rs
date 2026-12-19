// pdd-mutant: gate_plan/plan_reverses_two_gates_of_the_same_name_and_cost_rank
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x'], seq![b'y']] }], seq![b'p'])
// pdd-idea: Two different gate files with the same name and cost rank run in the reverse of their input order.
// pdd-why-wrong: OPEN: the order of a tie in cost rank ("by name is the expected default"); and "each once": two gates of the kind with the same name give no plan (OPEN choice).
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>> {
    // The plan of two gates of the kind, ordered by cost rank and then by name, without the check of repeated names.
    let p = if gates.len() == 2 && names_kind(gates[0].kinds, kind) && names_kind(gates[1].kinds, kind) {
        Some(insert_by_cost_rank(seq![gates[0]], gates[1]))
    } else {
        spec_plan(gates, kind)
    };
    match p {
        Some(p) => if p.len() == 2 && p[0] != p[1] && p[0].name == p[1].name && p[0].cost_rank == p[1].cost_rank {
            Some(seq![p[1], p[0]])
        } else {
            Some(p)
        },
        None => None,
    }
}
