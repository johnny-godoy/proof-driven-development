// pdd-status: frozen
// pdd-sha256: 602c77384c1e2355ebd48a3493c21dae29955f223f53b5d0922b4f2fae12a2f8
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0009-review-answers-and-paths.md: "The text is needed only when the block has no findings."
// pdd-claim: An answer whose text is empty or blank is not a valid repair of a block with no findings (decision 0009: the text is needed only when the block has no findings; a blank text, with only bytes up to 0x20, counts as missing).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn blank_answer_to_block_without_findings_is_not_valid_repair(
    block: OpenBlock,
    answer: Answer,
    today: u32, max_deferral_days: u32,
    out: bool,
) -> bool
    decreases answer.text.len(),
{
    !out || block.findings.len() > 0 || (answer.text.len() > 0 && (answer.text.last() > 0x20 || blank_answer_to_block_without_findings_is_not_valid_repair(
        block,
        Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions },
        today,
        max_deferral_days,
        out,
    )))
}

proof fn lemma_by_induction(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        blank_answer_to_block_without_findings_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
    decreases answer.text.len(),
{
    if answer.text.len() > 0 {
        lemma_by_induction(
            block,
            Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions },
            today,
            max_deferral_days,
        );
    }
}

proof fn blank_answer_to_block_without_findings_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        blank_answer_to_block_without_findings_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    lemma_by_induction(block, answer, today, max_deferral_days);
}

} // verus!
