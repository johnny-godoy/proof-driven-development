// pdd-mutant: unit_loop/statement_writer_may_hand_in_a_smaller_number
// pdd-input: (5, at(Stage::Statements, 7, false, 5), Outcome::NewText { text: 6 })
// pdd-idea: After a rejection any other number counts as a new text, also an older one that was approved before.
// pdd-why-wrong: "the approved text is the text that the code was proved against"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o { Outcome::NewText { text } => if u.stage is Statements && text != u.text { LoopUnit { stage: Stage::Attack, text: text, approved: false, rounds_left: u.rounds_left, send_backs_left: u.send_backs_left } } else { spec_after(limit, u, o) }, _ => spec_after(limit, u, o) }
}
