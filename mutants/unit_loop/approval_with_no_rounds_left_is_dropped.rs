// pdd-mutant: unit_loop/approval_with_no_rounds_left_is_dropped
// pdd-input: (5, at(Stage::BranchCheck, 7, false, 0), Outcome::Approved { text: 7 })
// pdd-idea: The guard for used rounds also drops the approval, so a unit that passed in its last round waits forever.
// pdd-why-wrong: "The loop always ends: with a finished unit, or with a question for you."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is BranchCheck && u.rounds_left == 0 && o == (Outcome::Approved { text: u.text }) { u } else { spec_after(limit, u, o) }
}
