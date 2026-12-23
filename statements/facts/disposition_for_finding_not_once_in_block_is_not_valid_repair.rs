// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
// pdd-claim: An answer is not a valid repair when it has a disposition for a finding id that the block does not hold exactly once (depends on the open choices: a disposition for a finding outside the block makes the answer not valid; a block that repeats a finding id has no valid answer).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// Several dispositions: each one alone. One disposition: drop each finding with another id, until one is left.
pub open spec fn disposition_for_finding_not_once_in_block_is_not_valid_repair(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool) -> bool
    decreases answer.dispositions.len(), block.findings.len(),
{
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if !out || dispositions.len() == 0 {
        true
    } else if dispositions.len() > 1 {
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days, out) && disposition_for_finding_not_once_in_block_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![last] }, today, max_deferral_days, out)
    } else if findings.len() == 0 {
        false
    } else if finding != last.finding {
        disposition_for_finding_not_once_in_block_is_not_valid_repair(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days, out)
    } else {
        findings.len() == 1 || (findings[findings.len() - 2] != last.finding && disposition_for_finding_not_once_in_block_is_not_valid_repair(OpenBlock { phase: block.phase, findings: findings.drop_last().drop_last().push(finding) }, answer, today, max_deferral_days, out))
    }
}

/// To drop the last finding but one changes the count by one if it has this id.
proof fn lemma_drop_finding(id: u32, findings: Seq<u32>)
    requires
        findings.len() >= 2,
    ensures
        count_findings_with_id(id, findings) == count_findings_with_id(
            id,
            findings.drop_last().drop_last().push(findings.last()),
        ) + if findings[findings.len() - 2] == id {
            1nat
        } else {
            0nat
        },
{
    let rest = findings.drop_last().drop_last();
    assert(rest.push(findings.last()).drop_last() =~= rest);
    assert(count_findings_with_id(id, findings.drop_last()) == count_findings_with_id(id, rest) + if findings[findings.len() - 2] == id {
        1nat
    } else {
        0nat
    });
}

proof fn lemma_accepts(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    requires
        each_disposition_has_one_finding(answer.dispositions, block.findings),
    ensures
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, answer, today, max_deferral_days, true),
    decreases answer.dispositions.len(), block.findings.len(),
{
    reveal_with_fuel(each_disposition_has_one_finding, 2);
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if dispositions.len() == 0 {
    } else if dispositions.len() > 1 {
        lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
        lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![last] }, today, max_deferral_days);
    } else if findings.len() == 0 {
    } else if finding != last.finding {
        lemma_accepts(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
    } else if findings.len() > 1 {
        lemma_drop_finding(last.finding, findings);
        let kept = findings.drop_last().drop_last().push(finding);
        assert(count_findings_with_id(last.finding, kept) >= 1);
        lemma_accepts(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
    }
}

proof fn disposition_for_finding_not_once_in_block_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    if spec_repair_valid(block, answer, today, max_deferral_days) {
        lemma_accepts(block, answer, today, max_deferral_days);
    }
}

} // verus!
