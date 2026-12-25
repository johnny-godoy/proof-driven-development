// pdd-mutant: unit_loop/change_of_the_spec_in_the_spec_stage_keeps_the_used_rounds
// pdd-input: (5, at(Stage::Spec, 7, false, 2), Outcome::ChangeSpec { text: 7, by: Sender::Owner })
// pdd-idea: An owner who asks for another spec while the spec is written changes nothing, so the rounds do not start again.
// pdd-why-wrong: "The driver stops and asks you after five rounds, because a unit that still has survivors then is probably too big."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    if u.stage is Spec && o is ChangeSpec { u } else { spec_after(limit, u, o) }
}
