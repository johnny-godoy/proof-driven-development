// pdd-mutant: gate_plan/plan_reverses_two_gates_of_the_same_name_and_cost_rank
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x'], seq![b'y']] }], seq![b'p'])
// pdd-idea: Two different gate files with the same name and cost rank run in the reverse of their input order.
// pdd-why-wrong: OPEN: the order of a tie in cost rank ("by name is the expected default"); the spec keeps input order when the names are also equal, and the source does not order that case.
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Seq<Gate> {
    let p = spec_plan(gates, kind);
    if p.len() == 2 && p[0] != p[1] && p[0].name == p[1].name && p[0].cost_rank == p[1].cost_rank {
        seq![p[1], p[0]]
    } else {
        p
    }
}
