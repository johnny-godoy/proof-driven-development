// pdd-status: frozen
// pdd-sha256: 31e4694cfa4259275143978c846d91f423a5fb45fedb03fec26de9c38f35ea2d
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"; and decisions/0009-review-answers-and-paths.md: "One decision for a repeated number settles every finding with that number."
// pdd-claim: An answer is a valid repair when it names the phase of the open block, has a text that is not blank if the block has no findings, and has for each finding of the block exactly one disposition, which is complete; no other disposition and no other text matters (decision 0009: the text is needed only when the block has no findings; a disposition for a finding that the block does not have is ignored, complete or not; one disposition for a repeated finding id settles every finding with that id; a blank text, with only bytes up to 0x20, counts as missing; a due day from today to the limit is accepted, both included).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// The answer is valid, or something is missing: the phase, the text of an answer to a block with no findings, or the
// one complete disposition of some finding. Several findings: each one alone. One finding: drop each disposition for
// another finding, until one is left. A last byte that is blank is dropped too.
pub open spec fn answer_that_settles_open_block_is_valid_repair(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool) -> bool
    decreases
            block.findings.len(),
            answer.dispositions.len(),
            answer.text.len(),
            match answer.dispositions.last().disposition {
                Disposition::Accepted => 0,
                Disposition::Rejected { clause } => clause.len(),
                Disposition::Deferred { reason, due_day } => reason.len(),
            },
{
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if out || answer.phase != block.phase {
        true
    } else if findings.len() == 0 {
        answer.text.len() == 0 || (answer.text.last() <= 0x20 && answer_that_settles_open_block_is_valid_repair(block, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: dispositions }, today, max_deferral_days, out))
    } else if findings.len() > 1 {
        answer_that_settles_open_block_is_valid_repair(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days, out) || answer_that_settles_open_block_is_valid_repair(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, max_deferral_days, out)
    } else if dispositions.len() == 0 {
        true
    } else if last.finding != finding {
        answer_that_settles_open_block_is_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days, out)
    } else if dispositions.len() > 1 {
        dispositions[dispositions.len() - 2].finding == finding || answer_that_settles_open_block_is_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last().drop_last().push(last) }, today, max_deferral_days, out)
    } else {
        match last.disposition {
            Disposition::Accepted => false,
            Disposition::Rejected { clause } => {
                clause.len() == 0 || (clause.last() <= 0x20 && answer_that_settles_open_block_is_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }] }, today, max_deferral_days, out))
            },
            Disposition::Deferred { reason, due_day } => {
                ||| due_day < today
                ||| due_day - today > max_deferral_days
                ||| reason.len() == 0
                ||| reason.last() <= 0x20 && answer_that_settles_open_block_is_valid_repair(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }] }, today, max_deferral_days, out)
            },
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

proof fn lemma_rejects(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        spec_repair_valid(block, answer, today, max_deferral_days) || answer_that_settles_open_block_is_valid_repair(block, answer, today, max_deferral_days, false),
    decreases
            block.findings.len(),
            answer.dispositions.len(),
            answer.text.len(),
            match answer.dispositions.last().disposition {
                Disposition::Accepted => 0,
                Disposition::Rejected { clause } => clause.len(),
                Disposition::Deferred { reason, due_day } => reason.len(),
            },
{
    reveal_with_fuel(each_finding_has_one_complete_disposition, 2);
    reveal_with_fuel(each_disposition_for_finding_is_complete, 3);
    reveal_with_fuel(count_dispositions_for, 2);
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if answer.phase != block.phase {
    } else if findings.len() == 0 {
        if answer.text.len() > 0 {
            lemma_rejects(block, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: dispositions }, today, max_deferral_days);
        }
    } else if findings.len() > 1 {
        lemma_rejects(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
        lemma_rejects(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, max_deferral_days);
    } else if dispositions.len() == 0 {
    } else if last.finding != finding {
        lemma_rejects(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
    } else if dispositions.len() > 1 {
        lemma_drop_disposition(finding, dispositions);
        let kept = dispositions.drop_last().drop_last().push(last);
        assert(kept.drop_last() =~= dispositions.drop_last().drop_last());
        lemma_rejects(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
    } else {
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if clause.len() > 0 {
                lemma_rejects(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }] }, today, max_deferral_days);
            },
            Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
                lemma_rejects(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }] }, today, max_deferral_days);
            },
        }
    }
}

proof fn answer_that_settles_open_block_is_valid_repair_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_that_settles_open_block_is_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    lemma_rejects(block, answer, today, max_deferral_days);
}

} // verus!
