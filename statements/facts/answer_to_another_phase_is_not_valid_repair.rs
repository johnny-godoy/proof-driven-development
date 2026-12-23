// pdd-status: frozen
// pdd-sha256: ee5b553169b67387f4d0e946f543033dac51d178b652f35bcc71b9ecefc74bda
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
// pdd-claim: An answer that does not name the phase of the open block, older or later, is not a valid repair.
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn answer_to_another_phase_is_not_valid_repair(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool) -> bool {
    answer.phase != block.phase ==> !out
}

proof fn answer_to_another_phase_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_to_another_phase_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{

}

} // verus!
