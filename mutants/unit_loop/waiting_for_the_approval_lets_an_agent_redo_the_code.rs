// pdd-mutant: unit_loop/waiting_for_the_approval_lets_an_agent_redo_the_code
// pdd-input: (LoopUnit { stage: Stage::BranchCheck, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 2u32 })
// pdd-idea: In the branch stage an agent may send the code back, also while the unit only waits for the owner.
// pdd-why-wrong: "Only a review and the last check have findings. From another step, an agent sends nothing back."
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is BranchCheck && u.send_backs_left > 0 {
        Next { agent_may: AgentMay::RedoCode, ..spec_next_work(u) }
    } else {
        spec_next_work(u)
    }
}
