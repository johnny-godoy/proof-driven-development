// pdd-mutant: unit_loop/agent_redoes_the_code_while_the_last_check_waits
// pdd-input: (5u32, LoopUnit { stage: Stage::BranchCheck, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 1u32 }, Outcome::RedoCode { text: 7u64, by: Sender::Agent })
// pdd-idea: The branch stage counts as the last check also while it only waits for the approval.
// pdd-why-wrong: "Only a review and the last check have findings. From another step, an agent sends nothing back."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::RedoCode { text, by: Sender::Agent } => if u.stage is BranchCheck && !u.approved && u.send_backs_left > 0 && text == u.text {
            LoopUnit { stage: Stage::Code, send_backs_left: (u.send_backs_left - 1) as u32, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
