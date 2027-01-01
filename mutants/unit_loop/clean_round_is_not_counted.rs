// pdd-mutant: unit_loop/clean_round_is_not_counted
// pdd-input: (5, at(Stage::Attack, 7, false, 3), Outcome::RoundDone { text: 7, survivors: false })
// pdd-idea: Only a round with a survivor uses up a round.
// pdd-why-wrong: "The driver stops and asks you after five rounds"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Attack && u.rounds_left > 0 && o == (Outcome::RoundDone { text: u.text, survivors: false }) { LoopUnit { stage: Stage::StatementReview, ..u } } else { spec_after(limit, u, o) }
}
