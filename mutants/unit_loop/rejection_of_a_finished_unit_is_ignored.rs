// pdd-mutant: unit_loop/rejection_of_a_finished_unit_is_ignored
// pdd-input: (5, at(Stage::Done, 7, true, 3), Outcome::ChangeStatements { text: 7, by: Sender::Owner })
// pdd-idea: A finished unit cannot be reopened when the owner rejects a statement.
// pdd-why-wrong: "When you reject a statement, the unit goes back to step 3 with your reason, and the code that was built on it starts again."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Done && o is ChangeStatements { u } else { spec_after(limit, u, o) }
}
