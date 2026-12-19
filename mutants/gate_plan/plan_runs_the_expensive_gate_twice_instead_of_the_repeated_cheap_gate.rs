// pdd-mutant: gate_plan/plan_runs_the_expensive_gate_twice_instead_of_the_repeated_cheap_gate
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] }], seq![b'p'])
// pdd-idea: When the input holds a cheap gate twice and an expensive gate once, the plan holds the cheap gate once and the expensive gate twice.
// pdd-why-wrong: "The plan for a kind holds exactly the gates whose `kinds` name it, each once" (OPEN choice: two gates of the kind with the same name give no plan)
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>> {
    // The plan of three gates of the kind, ordered by cost rank and then by name, without the check of repeated names.
    let p = if gates.len() == 3 && names_kind(gates[0].kinds, kind) && names_kind(gates[1].kinds, kind)
        && names_kind(gates[2].kinds, kind) {
        Some(insert_by_cost_rank(insert_by_cost_rank(seq![gates[0]], gates[1]), gates[2]))
    } else {
        spec_plan(gates, kind)
    };
    match p {
        Some(p) => if p.len() == 3 && p[0] == p[1] && p[1] != p[2] {
            Some(seq![p[0], p[2], p[2]])
        } else {
            Some(p)
        },
        None => None,
    }
}
