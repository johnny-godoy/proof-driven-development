// pdd-mutant: unit_loop/changed_text_from_a_kill_restarts_the_rounds
// pdd-input: (5, at(Stage::Kill, 7, false, 1), Outcome::NewText { text: 8 })
// pdd-idea: A kill that hands in a new text gives the unit all rounds again, so the attack never ends.
// pdd-why-wrong: "The loop always ends: with a finished unit, or with a question for you."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o { Outcome::NewText { text } => if u.stage is Kill && u.rounds_left > 0 && text > u.text { LoopUnit { stage: Stage::Attack, text: text, approved: false, rounds_left: limit, send_backs_left: u.send_backs_left } } else { spec_after(limit, u, o) }, _ => spec_after(limit, u, o) }
}
