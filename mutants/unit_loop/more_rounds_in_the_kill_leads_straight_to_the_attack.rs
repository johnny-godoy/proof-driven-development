// pdd-mutant: unit_loop/more_rounds_in_the_kill_leads_straight_to_the_attack
// pdd-input: (5, at(Stage::Kill, 7, false, 0), Outcome::MoreRounds { text: 7 })
// pdd-idea: When the owner allows more rounds after a survivor, the unit attacks the same text again and never kills the survivor.
// pdd-why-wrong: Step 5: "Every mutant so far is killed or proved equal to the spec"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Kill && u.rounds_left == 0 && o == (Outcome::MoreRounds { text: u.text }) { LoopUnit { stage: Stage::Attack, rounds_left: limit, ..u } } else { spec_after(limit, u, o) }
}
