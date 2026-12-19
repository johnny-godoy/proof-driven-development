// pdd-mutant: gate_plan/plan_runs_the_expensive_gate_twice_instead_of_the_repeated_cheap_gate
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] }], seq![b'p'])
// pdd-idea: When the input holds a cheap gate twice and an expensive gate once, the plan holds the cheap gate once and the expensive gate twice.
// pdd-why-wrong: "The plan for a kind holds exactly the gates whose `kinds` name it, each once" (the spec keeps both gate files of a repeated gate, OPEN choice "Two gate files with the same name are both in the plan")
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Seq<Gate> {
    let p = spec_plan(gates, kind);
    if p.len() == 3 && p[0] == p[1] && p[1] != p[2] {
        seq![p[0], p[2], p[2]]
    } else {
        p
    }
}
