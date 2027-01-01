// pdd-mutant: unit_loop/new_unit_with_one_round_gets_one_send_back
// pdd-input: (1u32)
// pdd-idea: An agent gets no more send-backs than there are rounds, because each new text needs one.
// pdd-why-wrong: "It starts at two."
pub open spec fn mutant_new_unit(limit: u32) -> LoopUnit {
    LoopUnit { send_backs_left: if limit < 2 { limit } else { 2 }, ..spec_new_unit(limit) }
}
