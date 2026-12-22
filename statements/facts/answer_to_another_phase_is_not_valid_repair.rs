// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, section 5: "The core gets the event "Answer or repair applied" with that phase, so an answer to an old block is dropped"
// pdd-claim: An answer that names another phase than the open block is not a valid repair.
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn answer_to_another_phase_is_not_valid_repair(block: OpenBlock, answer: Answer, today: u32, out: bool) -> bool {
    answer.phase != block.phase ==> !out
}

proof fn answer_to_another_phase_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32)
    ensures
        answer_to_another_phase_is_not_valid_repair(block, answer, today, spec_repair_valid(block, answer, today)),
{

}

} // verus!
