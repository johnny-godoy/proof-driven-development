// pdd-mutant: unit_loop/check_of_the_branch_runs_while_the_page_is_open
// pdd-input: (at(Stage::BranchCheck, 7, false, 3))
// pdd-idea: The check of the branch starts beside the open page, as the code does, before the statements are merged.
// pdd-why-wrong: Step 9: "All gates pass on the whole branch, and the approved statements are in your branch."
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is BranchCheck { Next { work: Work::CheckBranch, approval_open: !u.approved, agent_may: spec_next_work(u).agent_may } } else { spec_next_work(u) }
}
