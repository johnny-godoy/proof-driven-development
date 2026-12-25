// pdd-mutant: unit_loop/approval_gives_an_agent_two_send_backs_again
// pdd-input: (5u32, LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 0u32 }, Outcome::Approved { text: 7u64 })
// pdd-idea: The owner has just looked at the unit when they approve, so an agent has two send-backs again.
// pdd-why-wrong: "When the owner sends the unit back, an agent has two times again": an approval sends nothing back.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::Approved { text } => if spec_after(limit, u, o) != u {
            LoopUnit { send_backs_left: 2, ..spec_after(limit, u, o) }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
