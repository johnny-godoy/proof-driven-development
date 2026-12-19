// pdd-mutant: gate_plan/plan_runs_the_most_expensive_gate_first
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'm'], kinds: seq![seq![b'p']], cost_rank: 15, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] }], seq![b'p'])
// pdd-idea: The plan moves its most expensive (last) gate to the front.
// pdd-why-wrong: "Run the cheap gates first."
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Option<Seq<Gate>> {
    match spec_plan(gates, kind) {
        Some(p) => if p.len() > 1 { Some(seq![p.last()] + p.drop_last()) } else { Some(p) },
        None => None,
    }
}
