// pdd-mutant: unit_loop/early_approval_in_the_statement_review_is_kept
// pdd-input: (5, at(Stage::StatementReview, 7, false, 3), Outcome::Approved { text: 7 })
// pdd-idea: An approval that arrives while the reviewer still reads the statements counts.
// pdd-why-wrong: Step 6: "Reviewer, then you" and "Every finding is decided."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is StatementReview && o == (Outcome::Approved { text: u.text }) { LoopUnit { approved: true, ..u } } else { spec_after(limit, u, o) }
}
