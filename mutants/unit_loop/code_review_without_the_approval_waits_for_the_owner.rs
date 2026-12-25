// pdd-mutant: unit_loop/code_review_without_the_approval_waits_for_the_owner
// pdd-input: (at(Stage::CodeReview, 7, false, 3))
// pdd-idea: The code is written before the approval, but its review waits for the owner.
// pdd-why-wrong: "It does not wait for the owner." and "The start is all that changes."
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is CodeReview && !u.approved { Next { work: Work::WaitForApproval, approval_open: true, agent_may: spec_next_work(u).agent_may } } else { spec_next_work(u) }
}
