// pdd-mutant: gate_plan/plan_drops_a_gate_that_names_the_kind_second
// pdd-input: (seq![Gate { name: seq![b'a'], kinds: seq![seq![b'p']], cost_rank: 10, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'm'], kinds: seq![seq![b'c'], seq![b'p']], cost_rank: 15, negative_controls: seq![seq![b'x']] }, Gate { name: seq![b'b'], kinds: seq![seq![b'p']], cost_rank: 20, negative_controls: seq![seq![b'x']] }], seq![b'p'])
// pdd-idea: The plan reads only the first kind of each gate, so a gate in the middle whose kinds are [code, proof] is left out of the proof plan.
// pdd-why-wrong: "The plan for a kind holds exactly the gates whose `kinds` name it"
pub open spec fn mutant_plan(gates: Seq<Gate>, kind: Seq<u8>) -> Seq<Gate>
    decreases gates.len(),
{
    if gates.len() == 0 {
        Seq::empty()
    } else if gates.last().kinds.len() > 0 && gates.last().kinds[0] == kind {
        insert_by_cost_rank(mutant_plan(gates.drop_last(), kind), gates.last())
    } else {
        mutant_plan(gates.drop_last(), kind)
    }
}
