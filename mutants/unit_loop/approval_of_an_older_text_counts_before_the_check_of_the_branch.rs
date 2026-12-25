// pdd-mutant: unit_loop/approval_of_an_older_text_counts_before_the_check_of_the_branch
// pdd-input: (5, at(Stage::BranchCheck, 8, false, 3), Outcome::Approved { text: 7 })
// pdd-idea: While the unit only waits for the approval, an approval of any earlier text counts.
// pdd-why-wrong: "the approved text is the text that the code was proved against"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o { Outcome::Approved { text } => if u.stage is BranchCheck && text <= u.text { LoopUnit { approved: true, ..u } } else { spec_after(limit, u, o) }, _ => spec_after(limit, u, o) }
}
