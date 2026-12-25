// pdd-mutant: unit_loop/new_unit_counts_its_first_text_as_already_handed_in
// pdd-input: (5)
// pdd-idea: A new unit starts with text number 1, so the first statements, with number 1, are ignored.
// pdd-why-wrong: "The loop always ends: with a finished unit, or with a question for you."
pub open spec fn mutant_new_unit(limit: u32) -> LoopUnit {
    LoopUnit { text: 1, ..spec_new_unit(limit) }
}
