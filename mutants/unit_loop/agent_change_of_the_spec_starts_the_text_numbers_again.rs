// pdd-mutant: unit_loop/agent_change_of_the_spec_starts_the_text_numbers_again
// pdd-input: (5u32, LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 2u32 }, Outcome::ChangeSpec { text: 7u64, by: Sender::Agent })
// pdd-idea: A new spec has no text yet, so the number goes back to 0 as for a new unit. A late approval of an old text can then fit a new one.
// pdd-why-wrong: "the approved text is the text that the code was proved against": a reused number breaks that link.
pub open spec fn mutant_after(limit: u32, u: LoopUnit, o: Outcome) -> LoopUnit {
    match o {
        Outcome::ChangeSpec { text, by: Sender::Agent } => if spec_after(limit, u, o) != u {
            LoopUnit { text: 0, ..spec_after(limit, u, o) }
        } else {
            spec_after(limit, u, o)
        },
        _ => spec_after(limit, u, o),
    }
}
