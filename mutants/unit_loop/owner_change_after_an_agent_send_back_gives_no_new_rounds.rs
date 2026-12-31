// pdd-mutant: unit_loop/owner_change_after_an_agent_send_back_gives_no_new_rounds
// pdd-input: (5u32, LoopUnit { stage: Stage::Statements, text: 7u64, approved: false, rounds_left: 1u32, send_backs_left: 1u32 }, Outcome::ChangeStatements { text: 7u64, by: Sender::Owner })
// pdd-idea: When an agent sent the unit to the statements already, the owner's rejection of the same text only renews the send-backs.
// pdd-why-wrong: "After your answer, all rounds start again": "Yes. All rounds again."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::ChangeStatements { text, by: Sender::Owner } => if u.stage is Statements && text == u.text && u.send_backs_left < 2 {
            LoopUnit { send_backs_left: 2, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
