// pdd-mutant: unit_loop/late_code_result_of_an_older_text_is_accepted_after_an_approval
// pdd-input: (5, at(Stage::Code, 8, true, 3), Outcome::CodeDone { text: 7 })
// pdd-idea: With the approval present, the text number of the code result is not compared.
// pdd-why-wrong: "the approved text is the text that the code was proved against"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Code && u.approved && o is CodeDone { LoopUnit { stage: Stage::CodeReview, ..u } } else { spec_after(limit, u, o) }
}
