// pdd-mutant: unit_loop/approval_that_crosses_an_agent_send_back_still_counts
// pdd-input: (5u32, LoopUnit { stage: Stage::Statements, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 1u32 }, Outcome::Approved { text: 7u64 })
// pdd-idea: The owner approves the text on the open page while an agent has just sent it back; the number still fits, so the approval counts.
// pdd-why-wrong: "The approved text is the text that the code was proved against": the text is being replaced, and no code of it is left.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::Approved { text } => if u.stage is Statements && text == u.text && u.text > 0 {
            LoopUnit { approved: true, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
