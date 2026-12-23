// pdd-status: frozen
// pdd-sha256: 8ce06d395afcb5107a029f5b289ea593496f12bc5fad9f7408663cbb3964db70
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
// pdd-claim: An answer is not a valid repair when a finding of the block does not have exactly one disposition, or when that disposition is not complete: a rejection needs a clause that is not blank, and a deferral needs a reason that is not blank and a due day from today to today plus max_deferral_days, both included (decision 0009: two dispositions for one finding make the answer invalid, also when they are equal; a blank text, with only bytes up to 0x20, counts as missing; a due day from today to the limit is accepted, both included).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// Several findings: each one alone. One finding: drop each disposition for another finding, until one is left.
pub open spec fn answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool) -> bool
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
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days, out) && answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, max_deferral_days, out)
    } else if dispositions.len() == 0 {
        false
    } else if last.finding != finding {
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days, out)
    } else if dispositions.len() > 1 {
        dispositions[dispositions.len() - 2].finding != finding && answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last().drop_last().push(last) }, today, max_deferral_days, out)
    } else {
        match last.disposition {
    Disposition::Accepted => true,
    Disposition::Rejected { clause } => clause.len() > 0 && (clause.last() > 0x20 || answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }] }, today, max_deferral_days, out)),
    Disposition::Deferred { reason, due_day } => today <= due_day && due_day - today <= max_deferral_days && reason.len() > 0 && (reason.last() > 0x20 || answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }] }, today, max_deferral_days, out)),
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

proof fn lemma_accepts(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    requires
        each_finding_has_one_complete_disposition(block.findings, answer.dispositions, today, max_deferral_days),
    ensures
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, true),
    decreases block.findings.len(), answer.dispositions.len(), match answer.dispositions.last().disposition {
    Disposition::Accepted => 0,
    Disposition::Rejected { clause } => clause.len(),
    Disposition::Deferred { reason, due_day } => reason.len(),
},
{
    reveal_with_fuel(each_finding_has_one_complete_disposition, 2);
    reveal_with_fuel(each_disposition_for_finding_is_complete, 3);
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if findings.len() == 0 {
    } else if findings.len() > 1 {
        lemma_accepts(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
        lemma_accepts(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, max_deferral_days);
    } else if dispositions.len() == 0 {
    } else if last.finding != finding {
        lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
    } else if dispositions.len() > 1 {
        lemma_drop_disposition(finding, dispositions);
        let kept = dispositions.drop_last().drop_last().push(last);
        assert(kept.drop_last() =~= dispositions.drop_last().drop_last());
        assert(count_dispositions_for(finding, kept) >= 1);
        lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
    } else {
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if !(clause.last() > 0x20) {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                reveal_with_fuel(count_dispositions_for, 2);
                lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
            Disposition::Deferred { reason, due_day } => if !(reason.last() > 0x20) {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                reveal_with_fuel(count_dispositions_for, 2);
                lemma_accepts(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
        }
    }
}

proof fn answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    if spec_repair_valid(block, answer, today, max_deferral_days) {
        lemma_accepts(block, answer, today, max_deferral_days);
    }
}

} // verus!
