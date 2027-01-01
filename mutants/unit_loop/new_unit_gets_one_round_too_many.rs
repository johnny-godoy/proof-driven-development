// pdd-mutant: unit_loop/new_unit_gets_one_round_too_many
// pdd-input: (4294967295u32)
// pdd-idea: A new unit gets limit + 1 rounds to count the first attack, which wraps to 0 at the largest limit.
// pdd-why-wrong: "The driver stops and asks you after five rounds"
pub open spec fn mutant_new_unit(limit: u32) -> LoopUnit {
    LoopUnit { rounds_left: if limit == u32::MAX { 0 } else { (limit + 1) as u32 }, ..spec_new_unit(limit) }
}
