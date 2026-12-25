// pdd-mutant: unit_loop/kill_that_changes_no_statement_keeps_its_number
// pdd-input: (5u32, LoopUnit { stage: Stage::Kill, text: 7u64, approved: false, rounds_left: 2u32, send_backs_left: 2u32 }, Outcome::NewText { text: 7u64 })
// pdd-idea: When each survivor is proved equal to the spec, the kill hands in the same number and the attack goes on.
// pdd-why-wrong: "After a kill, a new red team attacks again, in a new session": with one number for both, a late round result of the first attack fits the second.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::NewText { text } => if u.stage is Kill && u.rounds_left > 0 && text == u.text {
            LoopUnit { stage: Stage::Attack, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
