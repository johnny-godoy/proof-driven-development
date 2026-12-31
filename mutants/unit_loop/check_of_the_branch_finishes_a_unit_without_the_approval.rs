// pdd-mutant: unit_loop/check_of_the_branch_finishes_a_unit_without_the_approval
// pdd-input: (5, at(Stage::BranchCheck, 7, false, 3), Outcome::BranchChecked { text: 7 })
// pdd-idea: A passed check of the branch finishes the unit although the approval is missing.
// pdd-why-wrong: "A unit is finished only when you approved every statement"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is BranchCheck && o == (Outcome::BranchChecked { text: u.text }) { LoopUnit { stage: Stage::Done, ..u } } else { spec_after(limit, u, o) }
}
