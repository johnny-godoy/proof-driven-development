//! The statements of unit 5, taken together, fix the output of each spec function at every input.
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Every finding is disposed, the disposition is complete, the part is a name
// ---------------------------------------------------------------------------------------------------------------------

pub proof fn every_finding_disposed_statements_determine_spec(end: ReviewEnd, live_phase: u32, out: bool)
    requires
        every_finding_is_disposed_exactly_for_valid_review_of_live_phase_without_findings(end, live_phase, out),
    ensures
        out == spec_every_finding_disposed(end, live_phase),
{
}

pub proof fn disposition_complete_statements_determine_spec(disposition: Disposition, today: u32, max_deferral_days: u32, out: bool)
    requires
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(disposition, today, max_deferral_days, out),
    ensures
        out == spec_disposition_complete(disposition, today, max_deferral_days),
    decreases
            match disposition {
                Disposition::Accepted => 0,
                Disposition::Rejected { clause } => clause.len(),
                Disposition::Deferred { reason, due_day } => reason.len(),
            },
{
    match disposition {
        Disposition::Accepted => {},
        Disposition::Rejected { clause } => if clause.len() > 0 && !(clause.last() > 0x20) {
            disposition_complete_statements_determine_spec(
                Disposition::Rejected { clause: clause.drop_last() },
                today,
                max_deferral_days,
                out,
            );
        },
        Disposition::Deferred { reason, due_day } => if today <= due_day && due_day - today <= max_deferral_days
            && reason.len() > 0 && !(reason.last() > 0x20) {
            disposition_complete_statements_determine_spec(
                Disposition::Deferred { reason: reason.drop_last(), due_day },
                today,
                max_deferral_days,
                out,
            );
        },
    }
}

pub proof fn part_is_name_statements_determine_spec(part: Seq<u8>, out: bool)
    requires
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part, out),
    ensures
        out == spec_part_is_name(part),
    decreases part.len(),
{
    reveal_with_fuel(has_slash, 4);
    if part.len() == 0 || part == seq![b'.'] || part == seq![b'.', b'.'] || part.last() == b'/' {
    } else if part.len() == 1 || part.drop_last() == seq![b'.'] || part.drop_last() == seq![b'.', b'.'] {
    } else {
        part_is_name_statements_determine_spec(part.drop_last(), out);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The path is allowed
// ---------------------------------------------------------------------------------------------------------------------

proof fn path_statement_accepts_true_exactly_when_spec_allows_path(path: Path, outputs: Seq<AllowedOutput>)
    ensures
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, true) == spec_path_allowed(path, outputs),
    decreases path.len(), outputs.len(), path.last().len(),
{
    reveal_with_fuel(spec_path_allowed, 2);
    reveal_with_fuel(each_part_is_name, 2);
    reveal_with_fuel(has_slash, 4);
    let part = path.last();
    if path.len() == 0 || outputs.len() == 0 {
    } else if outputs.len() > 1 {
        path_statement_accepts_true_exactly_when_spec_allows_path(path, outputs.drop_last());
        path_statement_accepts_true_exactly_when_spec_allows_path(path, seq![outputs.last()]);
    } else {
        if part.len() > 1 {
            path_statement_accepts_true_exactly_when_spec_allows_path(seq![part.drop_last()], seq![AllowedOutput::File(seq![part.drop_last()])]);
        }
        if path.len() > 1 {
            path_statement_accepts_true_exactly_when_spec_allows_path(path.drop_last(), seq![AllowedOutput::File(path.drop_last())]);
        }
    }
}

pub proof fn path_allowed_statements_determine_spec(path: Path, outputs: Seq<AllowedOutput>, out: bool)
    requires
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, out),
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, out),
    ensures
        out == spec_path_allowed(path, outputs),
{
    path_statement_accepts_true_exactly_when_spec_allows_path(path, outputs);
}

// ---------------------------------------------------------------------------------------------------------------------
// The repair is valid, when the block has as many findings as the answer has dispositions
// ---------------------------------------------------------------------------------------------------------------------

proof fn disposition_in_list_is_counted(finding: u32, dispositions: Seq<FindingDisposition>, index: int)
    requires
        0 <= index < dispositions.len(),
        dispositions[index].finding == finding,
    ensures
        count_dispositions_for(finding, dispositions) >= 1,
    decreases dispositions.len(),
{
    if index < dispositions.len() - 1 {
        disposition_in_list_is_counted(finding, dispositions.drop_last(), index);
    }
}

proof fn finding_in_list_is_counted(id: u32, findings: Seq<u32>, index: int)
    requires
        0 <= index < findings.len(),
        findings[index] == id,
    ensures
        count_findings_with_id(id, findings) >= 1,
    decreases findings.len(),
{
    if index < findings.len() - 1 {
        finding_in_list_is_counted(id, findings.drop_last(), index);
    }
}

/// To drop the last disposition but one changes the count by one if it is for this finding.
proof fn dropping_last_disposition_but_one_lowers_count_if_it_matches(finding: u32, dispositions: Seq<FindingDisposition>)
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
proof fn dropping_last_finding_but_one_lowers_count_if_it_matches(id: u32, findings: Seq<u32>)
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

proof fn list_of_one_item_counts_that_item_once(x: u32, findings: Seq<u32>, dispositions: Seq<FindingDisposition>)
    ensures
        findings.len() == 1 ==> count_findings_with_id(x, findings) == if findings[0] == x { 1nat } else { 0nat },
        dispositions.len() == 1 ==> count_dispositions_for(x, dispositions) == if dispositions[0].finding == x { 1nat } else { 0nat },
{
    reveal_with_fuel(count_findings_with_id, 2);
    reveal_with_fuel(count_dispositions_for, 2);
}

proof fn recursion_over_findings_equals_quantifier(findings: Seq<u32>, dispositions: Seq<FindingDisposition>, today: u32, max_deferral_days: u32)
    ensures
        each_finding_has_one_disposition(findings, dispositions) <==> (forall|i: int|
            0 <= i < findings.len() ==> count_dispositions_for(#[trigger] findings[i], dispositions) == 1),
    decreases findings.len(),
{
    if findings.len() > 0 {
        let rest = findings.drop_last();
        recursion_over_findings_equals_quantifier(rest, dispositions, today, max_deferral_days);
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

proof fn recursion_over_dispositions_equals_quantifier(dispositions: Seq<FindingDisposition>, findings: Seq<u32>, today: u32, max_deferral_days: u32)
    ensures
        each_disposition_has_one_finding(dispositions, findings) <==> (forall|j: int|
            0 <= j < dispositions.len() ==> count_findings_with_id((#[trigger] dispositions[j]).finding, findings) == 1),
        each_disposition_is_complete(dispositions, today, max_deferral_days) <==> (forall|j: int|
            0 <= j < dispositions.len() ==> spec_disposition_complete((#[trigger] dispositions[j]).disposition, today, max_deferral_days)),
    decreases dispositions.len(),
{
    if dispositions.len() > 0 {
        let rest = dispositions.drop_last();
        recursion_over_dispositions_equals_quantifier(rest, findings, today, max_deferral_days);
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

proof fn settles_block_statement_accepts_true_exactly_when_lists_pair_up(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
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
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(OpenBlock { phase: block.phase, findings: seq![] }, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: seq![] }, today, max_deferral_days);
        }
    }
    if n == 0 || m == 0 {
    } else if n == 1 && m == 1 {
        list_of_one_item_counts_that_item_once(finding, findings, dispositions);
        list_of_one_item_counts_that_item_once(last.finding, findings, dispositions);
        assert(findings[0] == finding && dispositions[0] == last);
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if clause.len() > 0 {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                list_of_one_item_counts_that_item_once(finding, findings, less);
                settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
                assert(less[0].finding == last.finding);
            },
            Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                list_of_one_item_counts_that_item_once(finding, findings, less);
                settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
                assert(less[0].finding == last.finding);
            },
        }
    } else if n == 1 {
        assert(findings[0] == finding);
        if last.finding != finding {
            let kept = dispositions.drop_last();
            list_of_one_item_counts_that_item_once(finding, findings, kept);
            if kept.len() == 1 { list_of_one_item_counts_that_item_once(kept[0].finding, findings, kept); }
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < kept.len() ==> kept[j] == dispositions[j]);
        } else {
            let kept = dispositions.drop_last().drop_last().push(last);
            dropping_last_disposition_but_one_lowers_count_if_it_matches(finding, dispositions);
            disposition_in_list_is_counted(finding, kept, kept.len() - 1);
            list_of_one_item_counts_that_item_once(finding, findings, kept);
            if kept.len() == 1 { list_of_one_item_counts_that_item_once(kept[0].finding, findings, kept); }
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < m - 2 ==> kept[j] == dispositions[j]);
            assert(kept[m - 2] == dispositions[m - 1]);
        }
    } else if m == 1 {
        assert(dispositions[0] == last);
        if finding != last.finding {
            let kept = findings.drop_last();
            list_of_one_item_counts_that_item_once(last.finding, kept, dispositions);
            if kept.len() == 1 { list_of_one_item_counts_that_item_once(kept[0], kept, dispositions); }
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < kept.len() ==> kept[i] == findings[i]);
        } else {
            let kept = findings.drop_last().drop_last().push(finding);
            dropping_last_finding_but_one_lowers_count_if_it_matches(last.finding, findings);
            finding_in_list_is_counted(last.finding, kept, kept.len() - 1);
            list_of_one_item_counts_that_item_once(last.finding, kept, dispositions);
            if kept.len() == 1 { list_of_one_item_counts_that_item_once(kept[0], kept, dispositions); }
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < n - 2 ==> kept[i] == findings[i]);
            assert(kept[n - 2] == findings[n - 1]);
        }
    } else {
        if n <= m {
            let rest = findings.drop_last();
            let one = seq![finding];
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(OpenBlock { phase: block.phase, findings: rest }, answer, today, max_deferral_days);
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(OpenBlock { phase: block.phase, findings: one }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < n - 1 ==> rest[i] == findings[i]);
            assert(one[0] == findings[n - 1]);
            assert forall|i: int| 0 <= i < n implies #[trigger] findings[i] == (if i < n - 1 { rest[i] } else { one[0] }) by {}
        }
        if m <= n {
            let rest = dispositions.drop_last();
            let one = seq![last];
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, Answer { phase: answer.phase, text: answer.text, dispositions: rest }, today, max_deferral_days);
            settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, Answer { phase: answer.phase, text: answer.text, dispositions: one }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < m - 1 ==> rest[j] == dispositions[j]);
            assert(one[0] == dispositions[m - 1]);
            assert forall|j: int| 0 <= j < m implies #[trigger] dispositions[j] == (if j < m - 1 { rest[j] } else { one[0] }) by {}
        }
    }
}

proof fn counted_finding_is_in_list(id: u32, findings: Seq<u32>) -> (index: int)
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
        counted_finding_is_in_list(id, findings.drop_last())
    }
}

/// With lists of equal length, the statement about them accepts true exactly when the spec gives true.
proof fn settles_block_statement_with_equal_lengths_accepts_true_exactly_when_spec_is_true(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
)
    requires
        block.findings.len() == answer.dispositions.len(),
    ensures
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, true) == spec_repair_valid(block, answer, today, max_deferral_days),
{
    settles_block_statement_accepts_true_exactly_when_lists_pair_up(block, answer, today, max_deferral_days);
    recursion_over_findings_equals_quantifier(block.findings, answer.dispositions, today, max_deferral_days);
    recursion_over_dispositions_equals_quantifier(answer.dispositions, block.findings, today, max_deferral_days);
    if answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, true) {
        assert forall|j: int| 0 <= j < answer.dispositions.len() implies spec_disposition_complete(
            (#[trigger] answer.dispositions[j]).disposition,
            today,
            max_deferral_days,
        ) by {
            let i = counted_finding_is_in_list(answer.dispositions[j].finding, block.findings);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The repair is not valid, when the numbers of findings and dispositions differ
// ---------------------------------------------------------------------------------------------------------------------

/// The number of pairs of a finding and a disposition for it, counted finding by finding.
spec fn count_matching_pairs(findings: Seq<u32>, dispositions: Seq<FindingDisposition>) -> nat
    decreases findings.len(),
{
    if findings.len() == 0 {
        0
    } else {
        count_matching_pairs(findings.drop_last(), dispositions) + count_dispositions_for(findings.last(), dispositions)
    }
}

proof fn last_disposition_adds_its_findings_to_matching_pairs(findings: Seq<u32>, dispositions: Seq<FindingDisposition>)
    requires
        dispositions.len() > 0,
    ensures
        count_matching_pairs(findings, dispositions) == count_matching_pairs(findings, dispositions.drop_last())
            + count_findings_with_id(dispositions.last().finding, findings),
    decreases findings.len(),
{
    if findings.len() > 0 {
        last_disposition_adds_its_findings_to_matching_pairs(findings.drop_last(), dispositions);
    }
}

proof fn one_disposition_for_each_finding_gives_as_many_pairs_as_findings(
    findings: Seq<u32>,
    dispositions: Seq<FindingDisposition>,
)
    requires
        each_finding_has_one_disposition(findings, dispositions),
    ensures
        count_matching_pairs(findings, dispositions) == findings.len(),
    decreases findings.len(),
{
    if findings.len() > 0 {
        one_disposition_for_each_finding_gives_as_many_pairs_as_findings(findings.drop_last(), dispositions);
    }
}

proof fn no_dispositions_give_no_matching_pairs(findings: Seq<u32>, dispositions: Seq<FindingDisposition>)
    requires
        dispositions.len() == 0,
    ensures
        count_matching_pairs(findings, dispositions) == 0,
    decreases findings.len(),
{
    if findings.len() > 0 {
        no_dispositions_give_no_matching_pairs(findings.drop_last(), dispositions);
    }
}

proof fn one_finding_for_each_disposition_gives_as_many_pairs_as_dispositions(
    findings: Seq<u32>,
    dispositions: Seq<FindingDisposition>,
)
    requires
        each_disposition_has_one_finding(dispositions, findings),
    ensures
        count_matching_pairs(findings, dispositions) == dispositions.len(),
    decreases dispositions.len(),
{
    if dispositions.len() == 0 {
        no_dispositions_give_no_matching_pairs(findings, dispositions);
    } else {
        last_disposition_adds_its_findings_to_matching_pairs(findings, dispositions);
        one_finding_for_each_disposition_gives_as_many_pairs_as_dispositions(findings, dispositions.drop_last());
    }
}

proof fn lists_that_match_one_to_one_have_equal_length(findings: Seq<u32>, dispositions: Seq<FindingDisposition>)
    requires
        each_finding_has_one_disposition(findings, dispositions),
        each_disposition_has_one_finding(dispositions, findings),
    ensures
        findings.len() == dispositions.len(),
{
    one_disposition_for_each_finding_gives_as_many_pairs_as_findings(findings, dispositions);
    one_finding_for_each_disposition_gives_as_many_pairs_as_dispositions(findings, dispositions);
}

/// The converse of the private lemma in the statement file.
proof fn finding_once_in_block_statement_with_true_gives_one_finding_for_each_disposition(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
)
    requires
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, answer, today, max_deferral_days, true),
    ensures
        each_disposition_has_one_finding(answer.dispositions, block.findings),
    decreases answer.dispositions.len(), block.findings.len(),
{
    reveal_with_fuel(each_disposition_has_one_finding, 2);
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if dispositions.len() == 0 {
    } else if dispositions.len() > 1 {
        let one = seq![last];
        finding_once_in_block_statement_with_true_gives_one_finding_for_each_disposition(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
        finding_once_in_block_statement_with_true_gives_one_finding_for_each_disposition(block, Answer { phase: answer.phase, text: answer.text, dispositions: one }, today, max_deferral_days);
        assert(one.last() == last);
    } else if finding != last.finding {
        finding_once_in_block_statement_with_true_gives_one_finding_for_each_disposition(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
    } else if findings.len() == 1 {
        list_of_one_item_counts_that_item_once(last.finding, findings, dispositions);
    } else {
        let kept = findings.drop_last().drop_last().push(finding);
        dropping_last_finding_but_one_lowers_count_if_it_matches(last.finding, findings);
        finding_once_in_block_statement_with_true_gives_one_finding_for_each_disposition(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
    }
}

/// The converse of the private lemma in the statement file, for the number of dispositions.
proof fn one_complete_disposition_statement_with_true_gives_one_disposition_for_each_finding(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
)
    requires
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, true),
    ensures
        each_finding_has_one_disposition(block.findings, answer.dispositions),
    decreases block.findings.len(), answer.dispositions.len(),
{
    reveal_with_fuel(each_finding_has_one_disposition, 2);
    let findings = block.findings;
    let dispositions = answer.dispositions;
    let finding = findings.last();
    let last = dispositions.last();
    if findings.len() == 0 {
    } else if findings.len() > 1 {
        let one = seq![finding];
        one_complete_disposition_statement_with_true_gives_one_disposition_for_each_finding(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
        one_complete_disposition_statement_with_true_gives_one_disposition_for_each_finding(OpenBlock { phase: block.phase, findings: one }, answer, today, max_deferral_days);
        assert(one.last() == finding);
    } else if last.finding != finding {
        one_complete_disposition_statement_with_true_gives_one_disposition_for_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
    } else if dispositions.len() == 1 {
        list_of_one_item_counts_that_item_once(finding, findings, dispositions);
    } else {
        let kept = dispositions.drop_last().drop_last().push(last);
        dropping_last_disposition_but_one_lowers_count_if_it_matches(finding, dispositions);
        one_complete_disposition_statement_with_true_gives_one_disposition_for_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
    }
}

pub proof fn repair_valid_statements_determine_spec(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool)
    requires
        answer_to_another_phase_is_not_valid_repair(block, answer, today, max_deferral_days, out),
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, out),
        answer_with_blank_text_is_not_valid_repair(block, answer, today, max_deferral_days, out),
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, out),
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, answer, today, max_deferral_days, out),
    ensures
        out == spec_repair_valid(block, answer, today, max_deferral_days),
{
    if block.findings.len() == answer.dispositions.len() {
        settles_block_statement_with_equal_lengths_accepts_true_exactly_when_spec_is_true(block, answer, today, max_deferral_days);
    } else {
        if spec_repair_valid(block, answer, today, max_deferral_days) {
            lists_that_match_one_to_one_have_equal_length(block.findings, answer.dispositions);
        }
        if out {
            one_complete_disposition_statement_with_true_gives_one_disposition_for_each_finding(block, answer, today, max_deferral_days);
            finding_once_in_block_statement_with_true_gives_one_finding_for_each_disposition(block, answer, today, max_deferral_days);
            lists_that_match_one_to_one_have_equal_length(block.findings, answer.dispositions);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// All five functions
// ---------------------------------------------------------------------------------------------------------------------

pub proof fn statements_determine_spec(
    end: ReviewEnd,
    live_phase: u32,
    disposition: Disposition,
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
    part: Seq<u8>,
    path: Path,
    outputs: Seq<AllowedOutput>,
    every_finding_disposed_out: bool,
    disposition_complete_out: bool,
    repair_valid_out: bool,
    part_is_name_out: bool,
    path_allowed_out: bool,
)
    requires
        every_finding_is_disposed_exactly_for_valid_review_of_live_phase_without_findings(end, live_phase, every_finding_disposed_out),
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(disposition, today, max_deferral_days, disposition_complete_out),
        answer_to_another_phase_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, repair_valid_out),
        answer_with_blank_text_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part, part_is_name_out),
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, path_allowed_out),
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, path_allowed_out),
    ensures
        every_finding_disposed_out == spec_every_finding_disposed(end, live_phase),
        disposition_complete_out == spec_disposition_complete(disposition, today, max_deferral_days),
        repair_valid_out == spec_repair_valid(block, answer, today, max_deferral_days),
        part_is_name_out == spec_part_is_name(part),
        path_allowed_out == spec_path_allowed(path, outputs),
{
    every_finding_disposed_statements_determine_spec(end, live_phase, every_finding_disposed_out);
    disposition_complete_statements_determine_spec(disposition, today, max_deferral_days, disposition_complete_out);
    repair_valid_statements_determine_spec(block, answer, today, max_deferral_days, repair_valid_out);
    part_is_name_statements_determine_spec(part, part_is_name_out);
    path_allowed_statements_determine_spec(path, outputs, path_allowed_out);
}

} // verus!
