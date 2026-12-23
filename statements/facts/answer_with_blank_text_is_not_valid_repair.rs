// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, section 5: "`pdd answer FILE` reads a TOML file with the operation, the phase of the block, the answer text and one disposition for each review finding"
// pdd-claim: An answer whose text is empty or blank is not a valid repair (depends on the open choices: the answer text is required even when every finding has a disposition; a text with only bytes up to 0x20 is blank and does not count).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn answer_with_blank_text_is_not_valid_repair(
    block: OpenBlock,
    answer: Answer,
    today: u32, max_deferral_days: u32,
    out: bool,
) -> bool
    decreases answer.text.len(),
{
    !out || (answer.text.len() > 0 && (answer.text.last() > 0x20 || answer_with_blank_text_is_not_valid_repair(
        block,
        Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions },
        today,
        max_deferral_days,
        out,
    )))
}

proof fn lemma_by_induction(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_with_blank_text_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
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

proof fn answer_with_blank_text_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_with_blank_text_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    lemma_by_induction(block, answer, today, max_deferral_days);
}

} // verus!
