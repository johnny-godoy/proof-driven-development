// pdd-mutant: unit_loop/third_agent_finding_about_the_code_is_passed_on_to_the_last_check
// pdd-input: (5u32, LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: true, rounds_left: 3u32, send_backs_left: 0u32 }, Outcome::RedoCode { text: 7u64, by: Sender::Agent })
// pdd-idea: Without a send-back left, the review ends and the last check shows whether the finding matters.
// pdd-why-wrong: "An agent may send it back, but at most twice, and then it asks me." "At zero, each finding is a question for the owner."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::RedoCode { text, by: Sender::Agent } => if u.stage is CodeReview && u.send_backs_left == 0 && text == u.text {
            LoopUnit { stage: Stage::BranchCheck, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
