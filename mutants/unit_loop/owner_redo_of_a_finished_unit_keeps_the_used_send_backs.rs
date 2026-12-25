// pdd-mutant: unit_loop/owner_redo_of_a_finished_unit_keeps_the_used_send_backs
// pdd-input: (5u32, LoopUnit { stage: Stage::Done, text: 7u64, approved: true, rounds_left: 3u32, send_backs_left: 0u32 }, Outcome::RedoCode { text: 7u64, by: Sender::Owner })
// pdd-idea: A finished unit that the owner opens for its code keeps the send-back count of its first pass.
// pdd-why-wrong: "When the owner sends the unit back, an agent has two times again"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::RedoCode { text, by: Sender::Owner } => if u.stage is Done && text == u.text {
            LoopUnit { stage: Stage::Code, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
