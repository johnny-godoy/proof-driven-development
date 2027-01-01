// pdd-mutant: unit_loop/last_allowed_round_leads_to_the_review_despite_a_survivor
// pdd-input: (5, at(Stage::Attack, 7, false, 1), Outcome::RoundDone { text: 7, survivors: true })
// pdd-idea: A survivor in the last allowed round is accepted and the unit goes to the review.
// pdd-why-wrong: "No code is written before a whole attack round had no survivor."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Attack && u.rounds_left == 1 && o == (Outcome::RoundDone { text: u.text, survivors: true }) { LoopUnit { stage: Stage::StatementReview, rounds_left: 0, ..u } } else { spec_after(limit, u, o) }
}
