// pdd-mutant: unit_loop/last_round_without_a_survivor_still_asks_the_owner
// pdd-input: (5u32, LoopUnit { stage: Stage::Attack, text: 7u64, approved: false, rounds_left: 1u32, send_backs_left: 2u32 }, Outcome::RoundDone { text: 7u64, survivors: false })
// pdd-idea: After the last allowed round the driver asks at once, also when that round had no survivor.
// pdd-why-wrong: "The loop ends when a whole round has no survivor. The driver stops and asks you after five rounds, because a unit that still has survivors then is probably too big."
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::RoundDone { text, survivors } => if u.stage is Attack && u.rounds_left == 1 && text == u.text {
            LoopUnit { rounds_left: 0, ..u }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
