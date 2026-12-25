// pdd-mutant: unit_loop/new_number_with_a_gap_is_ignored
// pdd-input: (5, at(Stage::Statements, 7, false, 5), Outcome::NewText { text: 9 })
// pdd-idea: Only the next number counts, so a unit is stuck after a hand-in that failed its gates and used up a number.
// pdd-why-wrong: "A changed statement sends the unit back to the attack."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o { Outcome::NewText { text } => if text > u.text + 1 { u } else { spec_after(limit, u, o) }, _ => spec_after(limit, u, o) }
}
