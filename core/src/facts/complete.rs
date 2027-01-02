//! The statements of unit 5, taken together, fix the output of each spec function at every input.
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Where a finding stands, every finding is disposed, the disposition is complete, the part is a name
// ---------------------------------------------------------------------------------------------------------------------

pub proof fn standing_after_statements_determine_spec(standing: Standing, event: FindingEvent, out: Standing)
    requires
        last_decision_counts_and_a_check_changes_only_an_accepted_finding(standing, event, out),
    ensures
        out == spec_standing_after(standing, event),
{
}

proof fn lemma_reviewed_work_statement_is_spec(review: Review, work: Seq<u8>)
    ensures
        work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review, work, true) == spec_every_finding_disposed(review, work),
    decreases
            match review {
                Review::NoReviewer => 0,
                Review::Read { sessions, version, findings } => sessions.len() + findings.len(),
            },
{
    reveal_with_fuel(each_session_is_valid, 2);
    reveal_with_fuel(each_finding_is_settled, 2);
    if let Review::Read { sessions, version, findings } = review {
        if sessions.len() > 0 && findings.len() > 0 {
            lemma_reviewed_work_statement_is_spec(Review::Read { sessions, version, findings: findings.drop_last() }, work);
        } else if sessions.len() > 1 {
            lemma_reviewed_work_statement_is_spec(Review::Read { sessions: sessions.drop_last(), version, findings }, work);
        }
    }
}

pub proof fn every_finding_disposed_statements_determine_spec(review: Review, work: Seq<u8>, out: bool)
    requires
        work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review, work, out),
    ensures
        out == spec_every_finding_disposed(review, work),
{
    lemma_reviewed_work_statement_is_spec(review, work);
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
// The repair is valid
// ---------------------------------------------------------------------------------------------------------------------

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

/// An answer that the spec takes as valid settles the block, so the statement does not accept an output of false.
proof fn settling_statement_with_false_makes_spec_false(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
)
    requires
        answer_that_settles_open_block_is_valid_repair(block, answer, today, max_deferral_days, false),
    ensures
        !spec_repair_valid(block, answer, today, max_deferral_days),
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
        if answer.text.len() > 0 && !(answer.text.last() > 0x20) {
            settling_statement_with_false_makes_spec_false(block, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: dispositions }, today, max_deferral_days);
        }
    } else if findings.len() > 1 {
        let one = seq![finding];
        let others = OpenBlock { phase: block.phase, findings: findings.drop_last() };
        // The statement accepts false when the last finding or one of the others is not settled.
        if answer_that_settles_open_block_is_valid_repair(others, answer, today, max_deferral_days, false) {
            settling_statement_with_false_makes_spec_false(others, answer, today, max_deferral_days);
        } else {
            settling_statement_with_false_makes_spec_false(OpenBlock { phase: block.phase, findings: one }, answer, today, max_deferral_days);
        }
        assert(one.last() == finding);
    } else if dispositions.len() == 0 {
    } else if last.finding != finding {
        settling_statement_with_false_makes_spec_false(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
    } else if dispositions.len() > 1 {
        dropping_last_disposition_but_one_lowers_count_if_it_matches(finding, dispositions);
        let kept = dispositions.drop_last().drop_last().push(last);
        assert(kept.drop_last() =~= dispositions.drop_last().drop_last());
        assert(count_dispositions_for(finding, kept) >= 1);
        if dispositions[dispositions.len() - 2].finding != finding {
            settling_statement_with_false_makes_spec_false(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
        }
    } else {
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if clause.len() > 0 && !(clause.last() > 0x20) {
                let less = seq![FindingDisposition { finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                settling_statement_with_false_makes_spec_false(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
            Disposition::Deferred { reason, due_day } => if today <= due_day && due_day - today <= max_deferral_days
                && reason.len() > 0 && !(reason.last() > 0x20) {
                let less = seq![FindingDisposition { finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                settling_statement_with_false_makes_spec_false(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
        }
    }
}

/// The converse of the private lemma in the statement file.
proof fn one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
)
    requires
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, true),
    ensures
        each_finding_has_one_complete_disposition(block.findings, answer.dispositions, today, max_deferral_days),
    decreases
            block.findings.len(),
            answer.dispositions.len(),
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
    if findings.len() == 0 {
    } else if findings.len() > 1 {
        let one = seq![finding];
        one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
        one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(OpenBlock { phase: block.phase, findings: one }, answer, today, max_deferral_days);
        assert(one.last() == finding);
    } else if dispositions.len() == 0 {
    } else if last.finding != finding {
        one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
    } else if dispositions.len() > 1 {
        dropping_last_disposition_but_one_lowers_count_if_it_matches(finding, dispositions);
        let kept = dispositions.drop_last().drop_last().push(last);
        assert(kept.drop_last() =~= dispositions.drop_last().drop_last());
        assert(count_dispositions_for(finding, kept) >= 1);
        if dispositions[dispositions.len() - 2].finding != finding {
            one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
        }
    } else {
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if clause.len() > 0 && !(clause.last() > 0x20) {
                let less = seq![FindingDisposition { finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
            Disposition::Deferred { reason, due_day } => if today <= due_day && due_day - today <= max_deferral_days
                && reason.len() > 0 && !(reason.last() > 0x20) {
                let less = seq![FindingDisposition { finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
        }
    }
}

proof fn blank_answer_statement_with_true_gives_text_for_block_without_findings(
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
)
    requires
        block.findings.len() == 0,
        blank_answer_to_block_without_findings_is_not_valid_repair(block, answer, today, max_deferral_days, true),
    ensures
        has_text(answer.text),
    decreases answer.text.len(),
{
    if !(answer.text.last() > 0x20) {
        blank_answer_statement_with_true_gives_text_for_block_without_findings(block, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions }, today, max_deferral_days);
    }
}

pub proof fn repair_valid_statements_determine_spec(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32, out: bool)
    requires
        answer_to_another_phase_is_not_valid_repair(block, answer, today, max_deferral_days, out),
        answer_that_settles_open_block_is_valid_repair(block, answer, today, max_deferral_days, out),
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, out),
        blank_answer_to_block_without_findings_is_not_valid_repair(block, answer, today, max_deferral_days, out),
    ensures
        out == spec_repair_valid(block, answer, today, max_deferral_days),
{
    if out {
        one_complete_disposition_statement_with_true_gives_one_complete_disposition_for_each_finding(block, answer, today, max_deferral_days);
        if block.findings.len() == 0 {
            blank_answer_statement_with_true_gives_text_for_block_without_findings(block, answer, today, max_deferral_days);
        }
    } else {
        settling_statement_with_false_makes_spec_false(block, answer, today, max_deferral_days);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// All six functions
// ---------------------------------------------------------------------------------------------------------------------

pub proof fn statements_determine_spec(
    standing: Standing,
    event: FindingEvent,
    review: Review,
    work: Seq<u8>,
    disposition: Disposition,
    block: OpenBlock,
    answer: Answer,
    today: u32,
    max_deferral_days: u32,
    part: Seq<u8>,
    path: Path,
    outputs: Seq<AllowedOutput>,
    standing_after_out: Standing,
    every_finding_disposed_out: bool,
    disposition_complete_out: bool,
    repair_valid_out: bool,
    part_is_name_out: bool,
    path_allowed_out: bool,
)
    requires
        last_decision_counts_and_a_check_changes_only_an_accepted_finding(standing, event, standing_after_out),
        work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review, work, every_finding_disposed_out),
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(disposition, today, max_deferral_days, disposition_complete_out),
        answer_to_another_phase_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        answer_that_settles_open_block_is_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        blank_answer_to_block_without_findings_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, repair_valid_out),
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part, part_is_name_out),
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, path_allowed_out),
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, path_allowed_out),
    ensures
        standing_after_out == spec_standing_after(standing, event),
        every_finding_disposed_out == spec_every_finding_disposed(review, work),
        disposition_complete_out == spec_disposition_complete(disposition, today, max_deferral_days),
        repair_valid_out == spec_repair_valid(block, answer, today, max_deferral_days),
        part_is_name_out == spec_part_is_name(part),
        path_allowed_out == spec_path_allowed(path, outputs),
{
    standing_after_statements_determine_spec(standing, event, standing_after_out);
    every_finding_disposed_statements_determine_spec(review, work, every_finding_disposed_out);
    disposition_complete_statements_determine_spec(disposition, today, max_deferral_days, disposition_complete_out);
    repair_valid_statements_determine_spec(block, answer, today, max_deferral_days, repair_valid_out);
    part_is_name_statements_determine_spec(part, part_is_name_out);
    path_allowed_statements_determine_spec(path, outputs, path_allowed_out);
}

} // verus!
