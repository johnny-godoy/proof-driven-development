// pdd-mutant: unit_loop/rejection_during_the_code_review_keeps_the_built_code
// pdd-input: (5, at(Stage::CodeReview, 7, true, 3), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
// pdd-idea: A changed statement in the code review of an approved unit only takes back the approval.
// pdd-why-wrong: "When you reject a statement, the unit goes back to step 3 with your reason, and the code that was built on it starts again."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is CodeReview && u.approved && o == (Outcome::ChangeStatements { text: u.text, by: Sender::Owner }) { LoopUnit { approved: false, ..u } } else { spec_after(limit, u, o) }
}
