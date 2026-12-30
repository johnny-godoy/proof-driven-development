// pdd-mutant: unit_loop/owner_change_of_the_spec_while_it_is_written_is_ignored
// pdd-input: (5u32, LoopUnit { stage: Stage::Spec, text: 7u64, approved: false, rounds_left: 1u32, send_backs_left: 0u32 }, Outcome::ChangeSpec { text: 7u64, by: Sender::Owner })
// pdd-idea: The spec is being written anyway, so a change by the owner changes nothing, and the rounds and send-backs stay used.
// pdd-why-wrong: "After your answer, all rounds start again": "Yes. All rounds again."; "When the owner sends the unit back, an agent has two times again"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::ChangeSpec { text, by: Sender::Owner } => if u.stage is Spec {
            u
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
