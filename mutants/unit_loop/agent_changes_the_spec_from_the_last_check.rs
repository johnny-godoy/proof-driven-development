// pdd-mutant: unit_loop/agent_changes_the_spec_from_the_last_check
// pdd-input: (5u32, LoopUnit { stage: Stage::BranchCheck, text: 7u64, approved: true, rounds_left: 3u32, send_backs_left: 2u32 }, Outcome::ChangeSpec { text: 7u64, by: Sender::Agent })
// pdd-idea: The last check has findings too, so an agent may send the unit back to the spec from there.
// pdd-why-wrong: "What the owner approved, an agent does not change. After the approval, an agent can send back only the code."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::ChangeSpec { text, by: Sender::Agent } => if u.stage is BranchCheck && u.approved && u.send_backs_left > 0 && text == u.text {
            LoopUnit { stage: Stage::Spec, approved: false, send_backs_left: (u.send_backs_left - 1) as u32, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
