// pdd-mutant: unit_loop/kill_may_hand_in_the_same_number_again
// pdd-input: (5, at(Stage::Kill, 7, false, 3), Outcome::NewText { text: 7 })
// pdd-idea: A hand-in of a kill with the number of the attacked text goes to the attack, so an old result for that number fits again.
// pdd-why-wrong: "the approved text is the text that the code was proved against"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o { Outcome::NewText { text } => if u.stage is Kill && u.rounds_left > 0 && text >= u.text { LoopUnit { stage: Stage::Attack, text: text, approved: false, rounds_left: u.rounds_left, send_backs_left: u.send_backs_left } } else { spec_after(limit, u, o) }, _ => spec_after(limit, u, o) }
}
