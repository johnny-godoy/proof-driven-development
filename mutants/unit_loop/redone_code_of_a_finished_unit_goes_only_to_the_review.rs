// pdd-mutant: unit_loop/redone_code_of_a_finished_unit_goes_only_to_the_review
// pdd-input: (5, at(Stage::Done, 7, true, 3), Outcome::RedoCode { text: 7, by: Sender::Owner })
// pdd-idea: Redoing the code of a finished unit repeats only the review, on the refused code.
// pdd-why-wrong: Step 8: "Every finding is decided."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Done && o == (Outcome::RedoCode { text: u.text, by: Sender::Owner }) { LoopUnit { stage: Stage::CodeReview, ..u } } else { spec_after(limit, u, o) }
}
