// pdd-mutant: unit_loop/rejection_after_the_last_round_leaves_no_rounds
// pdd-input: (5, at(Stage::Kill, 7, false, 0), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
// pdd-idea: The rounds start again only when some are left, so the changed statements are never attacked.
// pdd-why-wrong: "A changed statement sends the unit back to the attack."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if !(u.stage is Spec) && u.rounds_left == 0 && o == (Outcome::ChangeStatements { text: u.text, by: Sender::Owner }) { LoopUnit { stage: Stage::Statements, text: u.text, approved: false, rounds_left: 0, send_backs_left: u.send_backs_left } } else { spec_after(limit, u, o) }
}
