// pdd-mutant: unit_loop/last_kill_starts_after_the_last_round
// pdd-input: (at(Stage::Kill, 7, false, 0))
// pdd-idea: After the last round the driver still starts the kill, in the kill stage only.
// pdd-why-wrong: "The driver stops and asks you after five rounds"
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is Kill && u.rounds_left == 0 { Next { work: Work::KillSurvivors, approval_open: false, agent_may: spec_next_work(u).agent_may } } else { spec_next_work(u) }
}
