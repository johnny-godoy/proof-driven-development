// pdd-mutant: unit_loop/approved_unit_skips_the_check_of_the_branch
// pdd-input: (5, at(Stage::CodeReview, 7, true, 3), Outcome::CodeReviewed { text: 7 })
// pdd-idea: When the approval is already there, a passed code review finishes the unit without the check of the whole branch.
// pdd-why-wrong: Step 9: "All gates pass on the whole branch"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is CodeReview && u.approved && o == (Outcome::CodeReviewed { text: u.text }) { LoopUnit { stage: Stage::Done, ..u } } else { spec_after(limit, u, o) }
}
