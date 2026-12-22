// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
// pdd-claim: An answer is not a valid repair when a finding of the block does not have exactly one disposition, or when that disposition is not complete (depends on the open choices: two equal dispositions for one finding are not valid; a blank clause or reason, or a past due date, is not complete; a due date of today is complete).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// Several findings: each one alone. One finding: drop each disposition for another finding, until one is left.
pub open spec fn answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block: OpenBlock, answer: Answer, today: u32, out: bool) -> bool
    decreases block.findings.len(), answer.dispositions.len(), match answer.dispositions.last().disposition {
    Disposition::Accepted => 0,
    Disposition::Rejected { clause } => clause.len(),
    Disposition::Deferred { reason, due_day } => reason.len(),
},
{
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if !out || findings.len() == 0 {
        true
    } else if findings.len() > 1 {
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, out) && answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, out)
    } else if dispositions.len() == 0 {
        false
    } else if last.finding != finding {
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, out)
    } else if dispositions.len() > 1 {
        dispositions[dispositions.len() - 2].finding != finding && answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last().drop_last().push(last) }, today, out)
    } else {
        match last.disposition {
    Disposition::Accepted => true,
    Disposition::Rejected { clause } => clause.len() > 0 && (clause.last() > 0x20 || answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }] }, today, out)),
    Disposition::Deferred { reason, due_day } => due_day >= today && reason.len() > 0 && (reason.last() > 0x20 || answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }] }, today, out)),
}
    }
}

/// To drop the last disposition but one changes the count by one if it is for this finding.
proof fn lemma_drop_disposition(finding: u32, dispositions: Seq<FindingDisposition>)
    requires
        dispositions.len() >= 2,
    ensures
        count_dispositions_for(finding, dispositions) == count_dispositions_for(
            finding,
            dispositions.drop_last().drop_last().push(dispositions.last()),
        ) + if dispositions[dispositions.len() - 2].finding == finding {
            1nat
        } else {
            0nat
        },
{
    let rest = dispositions.drop_last().drop_last();
    assert(rest.push(dispositions.last()).drop_last() =~= rest);
    assert(count_dispositions_for(finding, dispositions.drop_last()) == count_dispositions_for(finding, rest) + if dispositions[dispositions.len() - 2].finding == finding {
        1nat
    } else {
        0nat
    });
}

proof fn lemma_accepts(block: OpenBlock, answer: Answer, today: u32)
    requires
        each_finding_has_one_disposition(block.findings, answer.dispositions),
        each_disposition_is_complete(answer.dispositions, today),
    ensures
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, true),
    decreases block.findings.len(), answer.dispositions.len(), match answer.dispositions.last().disposition {
    Disposition::Accepted => 0,
    Disposition::Rejected { clause } => clause.len(),
    Disposition::Deferred { reason, due_day } => reason.len(),
},
{
    reveal_with_fuel(each_finding_has_one_disposition, 2);
    reveal_with_fuel(each_disposition_is_complete, 3);
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if findings.len() == 0 {
    } else if findings.len() > 1 {
        lemma_accepts(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today);
        lemma_accepts(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today);
    } else if dispositions.len() == 0 {
    } else if last.finding != finding {
        lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today);
    } else if dispositions.len() > 1 {
        lemma_drop_disposition(finding, dispositions);
        let kept = dispositions.drop_last().drop_last().push(last);
        assert(kept.drop_last() =~= dispositions.drop_last().drop_last());
        assert(count_dispositions_for(finding, kept) >= 1);
        lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today);
    } else {
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if !(clause.last() > 0x20) {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                reveal_with_fuel(count_dispositions_for, 2);
                lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today);
            },
            Disposition::Deferred { reason, due_day } => if !(reason.last() > 0x20) {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                reveal_with_fuel(count_dispositions_for, 2);
                lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today);
            },
        }
    }
}

proof fn answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32)
    ensures
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, spec_repair_valid(block, answer, today)),
{
    if spec_repair_valid(block, answer, today) {
        lemma_accepts(block, answer, today);
    }
}

} // verus!
