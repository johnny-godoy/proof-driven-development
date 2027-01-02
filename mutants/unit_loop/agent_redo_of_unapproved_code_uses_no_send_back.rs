// pdd-mutant: unit_loop/agent_redo_of_unapproved_code_uses_no_send_back
// pdd-input: (5u32, LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 1u32 }, Outcome::RedoCode { text: 7u64, by: Sender::Agent })
// pdd-idea: Before the approval the code is provisional, so sending back only the code does not count.
// pdd-why-wrong: "An agent may send it back, but at most twice, and then it asks me." The unit counts each time, also when only the code goes back.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::RedoCode { text, by: Sender::Agent } => if !u.approved && spec_after(limit, u, o) != u {
            LoopUnit { send_backs_left: u.send_backs_left, ..spec_after(limit, u, o) }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
