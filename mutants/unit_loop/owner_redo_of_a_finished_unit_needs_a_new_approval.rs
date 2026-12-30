// pdd-mutant: unit_loop/owner_redo_of_a_finished_unit_needs_a_new_approval
// pdd-input: (5u32, LoopUnit { stage: Stage::Done, text: 7u64, approved: true, rounds_left: 3u32, send_backs_left: 2u32 }, Outcome::RedoCode { text: 7u64, by: Sender::Owner })
// pdd-idea: A finished unit goes through the loop again, so its approval is asked again, also when only the code changes.
// pdd-why-wrong: "You can send back only the code": "Yes. The statements and the approval stay."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::RedoCode { text, by: Sender::Owner } => if u.stage is Done && text == u.text {
            LoopUnit { stage: Stage::Code, approved: false, send_backs_left: 2, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
