// pdd-mutant: unit_loop/new_statements_give_an_agent_two_send_backs_again
// pdd-input: (5u32, LoopUnit { stage: Stage::Statements, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 0u32 }, Outcome::NewText { text: 8u64 })
// pdd-idea: The two send-backs are counted for each text, not for the unit.
// pdd-why-wrong: "An agent may send it back, but at most twice, and then it asks me." and "When the owner sends the unit back, an agent has two times again": nobody else gives them again.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::NewText { text } => if u.stage is Statements && spec_after(limit, u, o) != u {
            LoopUnit { send_backs_left: 2, ..spec_after(limit, u, o) }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
