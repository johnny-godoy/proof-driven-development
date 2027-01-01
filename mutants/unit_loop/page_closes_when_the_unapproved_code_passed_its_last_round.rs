// pdd-mutant: unit_loop/page_closes_when_the_unapproved_code_passed_its_last_round
// pdd-input: (at(Stage::Code, 7, false, 0))
// pdd-idea: The page with the statements is not open when the clean round was the last allowed one.
// pdd-why-wrong: "the driver marks the statements `provisional` and starts the code. It does not wait for the owner."
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is Code && u.rounds_left == 0 { Next { work: Work::WriteCode, approval_open: false, agent_may: spec_next_work(u).agent_may } } else { spec_next_work(u) }
}
