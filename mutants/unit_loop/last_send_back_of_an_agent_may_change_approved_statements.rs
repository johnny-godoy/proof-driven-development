// pdd-mutant: unit_loop/last_send_back_of_an_agent_may_change_approved_statements
// pdd-input: (LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: true, rounds_left: 3u32, send_backs_left: 1u32 })
// pdd-idea: With one send-back left the code review may choose any target, also the approved statements.
// pdd-why-wrong: "After the approval, an agent can send back only the code."
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is CodeReview && u.send_backs_left == 1 {
        Next { agent_may: AgentMay::SendBack, ..spec_next_work(u) }
    } else {
        spec_next_work(u)
    }
}
