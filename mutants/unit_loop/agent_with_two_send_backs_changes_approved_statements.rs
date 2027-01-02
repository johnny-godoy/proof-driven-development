// pdd-mutant: unit_loop/agent_with_two_send_backs_changes_approved_statements
// pdd-input: (5u32, LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: true, rounds_left: 3u32, send_backs_left: 2u32 }, Outcome::ChangeStatements { text: 7u64, by: Sender::Agent })
// pdd-idea: The approval protects the statements only from the second send-back on; with both left, the code review may still reject them and drop the approval.
// pdd-why-wrong: "After the approval, an agent can send back only the code. A finding about an approved statement is a question for the owner."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::ChangeStatements { text, by: Sender::Agent } => if u.stage is CodeReview && u.approved && u.send_backs_left == 2 && text == u.text {
            LoopUnit { stage: Stage::Statements, approved: false, send_backs_left: 1, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
