// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Repair valid" is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
// pdd-claim: An answer with as many dispositions as the block has findings is a valid repair exactly when it names the phase of the open block, its text is not blank, and the findings and the dispositions pair up one to one with each disposition complete, where a deferral needs a due day from today to today plus max_deferral_days, both included; when the numbers differ, a valid answer would still need the phase, the text, and for each item of the shorter list exactly one partner in the longer list, with a complete disposition (depends on the open choices: the answer text is required even when every finding has a disposition; a block with no findings needs only the phase and the text; a repeated finding id or an equal second disposition makes the answer not valid; both ends of the range of due days are accepted, today and today plus max_deferral_days; a due day before today is not complete; a text with only bytes up to 0x20 is blank and does not count).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// With `out` true, this checks what a valid answer needs. With `out` false, it says that one of these needs fails, or
// that the numbers differ. Two lists pair up when each item of the shorter one has exactly one partner in the longer
// one. Lists of the same length must do so in both directions.
pub open spec fn answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool) -> bool
    decreases
            block.findings.len() + answer.dispositions.len(),
            answer.text.len(),
            match answer.dispositions.last().disposition {
    Disposition::Accepted => 0,
    Disposition::Rejected { clause } => clause.len(),
    Disposition::Deferred { reason, due_day } => reason.len(),
},
            (if out { 0int } else { 1int }),
{
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if !out {
        findings.len() != dispositions.len() || !answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, true)
    } else {
        &&& answer.phase == block.phase
        &&& answer.text.len() > 0
        &&& answer.text.last() > 0x20 || answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(OpenBlock { phase: block.phase, findings: seq![] }, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: seq![] }, today, max_deferral_days, true)
        &&& if findings.len() == 0 || dispositions.len() == 0 {
            true
        } else if findings.len() == 1 && dispositions.len() == 1 {
            last.finding == finding && match last.disposition {
    Disposition::Accepted => true,
    Disposition::Rejected { clause } => clause.len() > 0 && (clause.last() > 0x20 || answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }] }, today, max_deferral_days, true)),
    Disposition::Deferred { reason, due_day } => today <= due_day && due_day - today <= max_deferral_days && reason.len() > 0 && (reason.last() > 0x20 || answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }] }, today, max_deferral_days, true)),
}
        } else if findings.len() == 1 {
            if last.finding != finding {
                answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days, true)
            } else {
                dispositions[dispositions.len() - 2].finding != finding && answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last().drop_last().push(last) }, today, max_deferral_days, true)
            }
        } else if dispositions.len() == 1 {
            if finding != last.finding {
                answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days, true)
            } else {
                findings[findings.len() - 2] != last.finding && answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(OpenBlock { phase: block.phase, findings: findings.drop_last().drop_last().push(finding) }, answer, today, max_deferral_days, true)
            }
        } else {
            &&& findings.len() <= dispositions.len() ==> answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days, true) && answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, max_deferral_days, true)
            &&& dispositions.len() <= findings.len() ==> answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days, true) && answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![last] }, today, max_deferral_days, true)
        }
    }
}

proof fn lemma_disposition_counts(finding: u32, dispositions: Seq<FindingDisposition>, index: int)
    requires
        0 <= index < dispositions.len(),
        dispositions[index].finding == finding,
    ensures
        count_dispositions_for(finding, dispositions) >= 1,
    decreases dispositions.len(),
{
    if index < dispositions.len() - 1 {
        lemma_disposition_counts(finding, dispositions.drop_last(), index);
    }
}

proof fn lemma_finding_counts(id: u32, findings: Seq<u32>, index: int)
    requires
        0 <= index < findings.len(),
        findings[index] == id,
    ensures
        count_findings_with_id(id, findings) >= 1,
    decreases findings.len(),
{
    if index < findings.len() - 1 {
        lemma_finding_counts(id, findings.drop_last(), index);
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

proof fn lemma_one_count(x: u32, findings: Seq<u32>, dispositions: Seq<FindingDisposition>)
    ensures
        findings.len() == 1 ==> count_findings_with_id(x, findings) == if findings[0] == x { 1nat } else { 0nat },
        dispositions.len() == 1 ==> count_dispositions_for(x, dispositions) == if dispositions[0].finding == x { 1nat } else { 0nat },
{
    reveal_with_fuel(count_findings_with_id, 2);
    reveal_with_fuel(count_dispositions_for, 2);
}

proof fn lemma_one_direction(findings: Seq<u32>, dispositions: Seq<FindingDisposition>, today: u32, max_deferral_days: u32)
    ensures
        each_finding_has_one_disposition(findings, dispositions) <==> (forall|i: int|
            0 <= i < findings.len() ==> count_dispositions_for(#[trigger] findings[i], dispositions) == 1),
    decreases findings.len(),
{
    if findings.len() > 0 {
        let rest = findings.drop_last();
        lemma_one_direction(rest, dispositions, today, max_deferral_days);
        assert forall|i: int| 0 <= i < rest.len() implies rest[i] == findings[i] by {}
        if each_finding_has_one_disposition(findings, dispositions) {
            assert forall|i: int| 0 <= i < findings.len() implies count_dispositions_for(
                #[trigger] findings[i],
                dispositions,
            ) == 1 by {
                if i < rest.len() {
                    assert(rest[i] == findings[i]);
                }
            }
        }
    }
}

proof fn lemma_other_direction(dispositions: Seq<FindingDisposition>, findings: Seq<u32>, today: u32, max_deferral_days: u32)
    ensures
        each_disposition_has_one_finding(dispositions, findings) <==> (forall|j: int|
            0 <= j < dispositions.len() ==> count_findings_with_id((#[trigger] dispositions[j]).finding, findings) == 1),
        each_disposition_is_complete(dispositions, today, max_deferral_days) <==> (forall|j: int|
            0 <= j < dispositions.len() ==> spec_disposition_complete((#[trigger] dispositions[j]).disposition, today, max_deferral_days)),
    decreases dispositions.len(),
{
    if dispositions.len() > 0 {
        let rest = dispositions.drop_last();
        lemma_other_direction(rest, findings, today, max_deferral_days);
        assert forall|j: int| 0 <= j < rest.len() implies rest[j] == dispositions[j] by {}
        if each_disposition_has_one_finding(dispositions, findings) {
            assert forall|j: int| 0 <= j < dispositions.len() implies count_findings_with_id(
                (#[trigger] dispositions[j]).finding,
                findings,
            ) == 1 by {
                if j < rest.len() {
                    assert(rest[j] == dispositions[j]);
                }
            }
        }
        if each_disposition_is_complete(dispositions, today, max_deferral_days) {
            assert forall|j: int| 0 <= j < dispositions.len() implies spec_disposition_complete(
                (#[trigger] dispositions[j]).disposition,
                today,
                max_deferral_days,
            ) by {
                if j < rest.len() {
                    assert(rest[j] == dispositions[j]);
                }
            }
        }
    }
}
proof fn lemma_accepts_exactly(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, true) <==> {
            &&& answer.phase == block.phase
            &&& has_text(answer.text)
            &&& block.findings.len() <= answer.dispositions.len() ==> forall|i: int|
                0 <= i < block.findings.len() ==> count_dispositions_for(
                    #[trigger] block.findings[i],
                    answer.dispositions,
                ) == 1
            &&& answer.dispositions.len() <= block.findings.len() ==> forall|j: int|
                0 <= j < answer.dispositions.len() ==> count_findings_with_id(
                    (#[trigger] answer.dispositions[j]).finding,
                    block.findings,
                ) == 1
            &&& forall|i: int, j: int|
                0 <= i < block.findings.len() && 0 <= j < answer.dispositions.len() && #[trigger] block.findings[i]
                    == (#[trigger] answer.dispositions[j]).finding ==> spec_disposition_complete(
                    answer.dispositions[j].disposition,
                    today,
                    max_deferral_days,
                )
        },
    decreases
            block.findings.len() + answer.dispositions.len(),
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
    let n = findings.len() as int;
    let m = dispositions.len() as int;
    if answer.text.len() > 0 {
        if !(answer.text.last() > 0x20) {
            lemma_accepts_exactly(OpenBlock { phase: block.phase, findings: seq![] }, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: seq![] }, today, max_deferral_days);
        }
    }
    if n == 0 || m == 0 {
    } else if n == 1 && m == 1 {
        lemma_one_count(finding, findings, dispositions);
        lemma_one_count(last.finding, findings, dispositions);
        assert(findings[0] == finding && dispositions[0] == last);
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if clause.len() > 0 {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                lemma_one_count(finding, findings, less);
                lemma_accepts_exactly(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
                assert(less[0].finding == last.finding);
            },
            Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                lemma_one_count(finding, findings, less);
                lemma_accepts_exactly(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
                assert(less[0].finding == last.finding);
            },
        }
    } else if n == 1 {
        assert(findings[0] == finding);
        if last.finding != finding {
            let kept = dispositions.drop_last();
            lemma_one_count(finding, findings, kept);
            if kept.len() == 1 { lemma_one_count(kept[0].finding, findings, kept); }
            lemma_accepts_exactly(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < kept.len() ==> kept[j] == dispositions[j]);
        } else {
            let kept = dispositions.drop_last().drop_last().push(last);
            lemma_drop_disposition(finding, dispositions);
            lemma_disposition_counts(finding, kept, kept.len() - 1);
            lemma_one_count(finding, findings, kept);
            if kept.len() == 1 { lemma_one_count(kept[0].finding, findings, kept); }
            lemma_accepts_exactly(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < m - 2 ==> kept[j] == dispositions[j]);
            assert(kept[m - 2] == dispositions[m - 1]);
        }
    } else if m == 1 {
        assert(dispositions[0] == last);
        if finding != last.finding {
            let kept = findings.drop_last();
            lemma_one_count(last.finding, kept, dispositions);
            if kept.len() == 1 { lemma_one_count(kept[0], kept, dispositions); }
            lemma_accepts_exactly(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < kept.len() ==> kept[i] == findings[i]);
        } else {
            let kept = findings.drop_last().drop_last().push(finding);
            lemma_drop_finding(last.finding, findings);
            lemma_finding_counts(last.finding, kept, kept.len() - 1);
            lemma_one_count(last.finding, kept, dispositions);
            if kept.len() == 1 { lemma_one_count(kept[0], kept, dispositions); }
            lemma_accepts_exactly(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < n - 2 ==> kept[i] == findings[i]);
            assert(kept[n - 2] == findings[n - 1]);
        }
    } else {
        if n <= m {
            let rest = findings.drop_last();
            let one = seq![finding];
            lemma_accepts_exactly(OpenBlock { phase: block.phase, findings: rest }, answer, today, max_deferral_days);
            lemma_accepts_exactly(OpenBlock { phase: block.phase, findings: one }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < n - 1 ==> rest[i] == findings[i]);
            assert(one[0] == findings[n - 1]);
            assert forall|i: int| 0 <= i < n implies #[trigger] findings[i] == (if i < n - 1 { rest[i] } else { one[0] }) by {}
        }
        if m <= n {
            let rest = dispositions.drop_last();
            let one = seq![last];
            lemma_accepts_exactly(block, Answer { phase: answer.phase, text: answer.text, dispositions: rest }, today, max_deferral_days);
            lemma_accepts_exactly(block, Answer { phase: answer.phase, text: answer.text, dispositions: one }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < m - 1 ==> rest[j] == dispositions[j]);
            assert(one[0] == dispositions[m - 1]);
            assert forall|j: int| 0 <= j < m implies #[trigger] dispositions[j] == (if j < m - 1 { rest[j] } else { one[0] }) by {}
        }
    }
}

proof fn lemma_finding_exists(id: u32, findings: Seq<u32>) -> (index: int)
    requires
        count_findings_with_id(id, findings) >= 1,
    ensures
        0 <= index < findings.len(),
        findings[index] == id,
    decreases findings.len(),
{
    if findings.last() == id {
        findings.len() - 1
    } else {
        lemma_finding_exists(id, findings.drop_last())
    }
}

proof fn answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block_holds(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    lemma_accepts_exactly(block, answer, today, max_deferral_days);
    lemma_one_direction(block.findings, answer.dispositions, today, max_deferral_days);
    lemma_other_direction(answer.dispositions, block.findings, today, max_deferral_days);
    if block.findings.len() == answer.dispositions.len() && answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, true) {
        assert forall|j: int| 0 <= j < answer.dispositions.len() implies spec_disposition_complete(
            (#[trigger] answer.dispositions[j]).disposition,
            today,
            max_deferral_days,
        ) by {
            let i = lemma_finding_exists(answer.dispositions[j].finding, block.findings);
        }
    }
}

} // verus!
