// pdd-mutant: unit_loop/kill_result_after_the_last_round_goes_to_the_attack
// pdd-input: (5, at(Stage::Kill, 7, false, 0), Outcome::NewText { text: 8 })
// pdd-idea: A kill result that arrives when no round is left still replaces the text, without the owner.
// pdd-why-wrong: "The driver stops and asks you after five rounds"
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o { Outcome::NewText { text } => if u.stage is Kill && u.rounds_left == 0 && text > u.text { LoopUnit { stage: Stage::Attack, text: text, approved: false, rounds_left: 0, send_backs_left: u.send_backs_left } } else { spec_after(limit, u, o) }, _ => spec_after(limit, u, o) }
}
