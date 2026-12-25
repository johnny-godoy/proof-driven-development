// pdd-mutant: unit_loop/more_rounds_give_an_agent_two_send_backs_again
// pdd-input: (5u32, LoopUnit { stage: Stage::Attack, text: 8u64, approved: false, rounds_left: 0u32, send_backs_left: 0u32 }, Outcome::MoreRounds { text: 8u64 })
// pdd-idea: The owner restarts all rounds and with them the send-backs of an agent.
// pdd-why-wrong: "When the owner sends the unit back, an agent has two times again": more rounds send nothing back.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::MoreRounds { text } => if spec_after(limit, u, o) != u {
            LoopUnit { send_backs_left: 2, ..spec_after(limit, u, o) }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
