// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, section 5: "`pdd answer FILE` reads a TOML file with the operation, the phase of the block, the answer text and one disposition for each review finding"
// pdd-claim: An answer whose text is empty or blank is not a valid repair (depends on the open choice: a text with only bytes up to 0x20 is blank and does not count).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn answer_with_blank_text_is_not_valid_repair(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    out: bool,
) -> bool
    decreases answer.text.len(),
{
    !out || (answer.text.len() > 0 && (answer.text.last() > 0x20 || answer_with_blank_text_is_not_valid_repair(
        block,
        Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions },
        today,
        out,
    )))
}

proof fn lemma_by_induction(block: OpenBlock, answer: Answer, today: u32)
    ensures
        answer_with_blank_text_is_not_valid_repair(block, answer, today, spec_repair_valid(block, answer, today)),
    decreases answer.text.len(),
{
    if answer.text.len() > 0 {
        lemma_by_induction(
            block,
            Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions },
            today,
        );
    }
}

proof fn answer_with_blank_text_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32)
    ensures
        answer_with_blank_text_is_not_valid_repair(block, answer, today, spec_repair_valid(block, answer, today)),
{
    lemma_by_induction(block, answer, today);
}

} // verus!
