// The code that decides the facts of the review, the answer and the changed paths.
//
// The driver reads the files and hands in plain values. Each function takes any value, so none has a `requires`.
//
// Each rule of the spec takes the last item off a sequence. Each loop here goes from the first item to the last, and
// its invariant says that the result so far is the rule at the first `i` items.
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------------------------------------

/// How the reviewer session of the operation ended. See `ReviewEnd`.
pub enum ExecReviewEnd {
    NoReviewer,
    TimedOut,
    NoValidResult,
    ValidResult { phase: u32, findings: Vec<u32> },
}

impl View for ExecReviewEnd {
    type V = ReviewEnd;

    open spec fn view(&self) -> ReviewEnd {
        match self {
            ExecReviewEnd::NoReviewer => ReviewEnd::NoReviewer,
            ExecReviewEnd::TimedOut => ReviewEnd::TimedOut,
            ExecReviewEnd::NoValidResult => ReviewEnd::NoValidResult,
            ExecReviewEnd::ValidResult { phase, findings } => ReviewEnd::ValidResult {
                phase: *phase,
                findings: findings@,
            },
        }
    }
}

/// The open block of the operation. See `OpenBlock`.
pub struct ExecOpenBlock {
    pub phase: u32,
    pub findings: Vec<u32>,
}

impl View for ExecOpenBlock {
    type V = OpenBlock;

    open spec fn view(&self) -> OpenBlock {
        OpenBlock { phase: self.phase, findings: self.findings@ }
    }
}

/// What the owner decides about one finding. See `Disposition`.
pub enum ExecDisposition {
    Accepted,
    Rejected { clause: Vec<u8> },
    Deferred { reason: Vec<u8>, due_day: u32 },
}

impl View for ExecDisposition {
    type V = Disposition;

    open spec fn view(&self) -> Disposition {
        match self {
            ExecDisposition::Accepted => Disposition::Accepted,
            ExecDisposition::Rejected { clause } => Disposition::Rejected { clause: clause@ },
            ExecDisposition::Deferred { reason, due_day } => Disposition::Deferred {
                reason: reason@,
                due_day: *due_day,
            },
        }
    }
}

/// One disposition, for one finding. See `FindingDisposition`.
pub struct ExecFindingDisposition {
    pub finding: u32,
    pub disposition: ExecDisposition,
}

impl View for ExecFindingDisposition {
    type V = FindingDisposition;

    open spec fn view(&self) -> FindingDisposition {
        FindingDisposition { finding: self.finding, disposition: self.disposition@ }
    }
}

/// The parsed answer of the owner. See `Answer`.
pub struct ExecAnswer {
    pub phase: u32,
    pub text: Vec<u8>,
    pub dispositions: Vec<ExecFindingDisposition>,
}

impl View for ExecAnswer {
    type V = Answer;

    open spec fn view(&self) -> Answer {
        Answer { phase: self.phase, text: self.text@, dispositions: view_each(self.dispositions@) }
    }
}

/// One entry of `outputs` in the operation file. See `AllowedOutput`.
pub enum ExecAllowedOutput {
    File(Vec<Vec<u8>>),
    Directory(Vec<Vec<u8>>),
}

impl View for ExecAllowedOutput {
    type V = AllowedOutput;

    open spec fn view(&self) -> AllowedOutput {
        match self {
            ExecAllowedOutput::File(file) => AllowedOutput::File(view_each(file@)),
            ExecAllowedOutput::Directory(directory) => AllowedOutput::Directory(view_each(directory@)),
        }
    }
}

/// The view of each item, in the same order.
pub open spec fn view_each<T: View>(items: Seq<T>) -> Seq<T::V> {
    Seq::new(items.len(), |i: int| items[i]@)
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 1: every finding has a disposition
// ---------------------------------------------------------------------------------------------------------------------

/// The fact "every review finding has a disposition".
pub fn every_finding_disposed(end: &ExecReviewEnd, live_phase: u32) -> (r: bool)
    ensures
        every_finding_is_disposed_exactly_for_valid_review_of_live_phase_without_findings(end@, live_phase, r),
{
    match end {
        ExecReviewEnd::NoReviewer => false,
        ExecReviewEnd::TimedOut => false,
        ExecReviewEnd::NoValidResult => false,
        ExecReviewEnd::ValidResult { phase, findings } => *phase == live_phase && findings.len() == 0,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 2: the repair is valid
// ---------------------------------------------------------------------------------------------------------------------

/// The text has a byte that is not a space or an ASCII control character.
fn text_is_not_blank(text: &Vec<u8>) -> (r: bool)
    ensures
        r == has_text(text@),
{
    let mut found = false;
    let mut i: usize = 0;
    while i < text.len()
        invariant
            i <= text.len(),
            found == has_text(text@.take(i as int)),
        decreases text.len() - i,
    {
        proof {
            lemma_take_one_more(text@, i as int);
        }
        found = found || text[i] > 0x20;
        i += 1;
    }
    assert(text@.take(i as int) =~= text@);
    found
}

/// The disposition has all the content that it needs.
pub fn disposition_complete(disposition: &ExecDisposition, today: u32, max_deferral_days: u32) -> (r: bool)
    ensures
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(disposition@, today, max_deferral_days, r),
        r == spec_disposition_complete(disposition@, today, max_deferral_days),
{
    proof {
        lemma_disposition_complete_meets_statement(disposition@, today, max_deferral_days);
    }
    match disposition {
        ExecDisposition::Accepted => true,
        ExecDisposition::Rejected { clause } => text_is_not_blank(clause),
        ExecDisposition::Deferred { reason, due_day } => {
            // The test `today <= *due_day` comes first, so the subtraction cannot overflow.
            text_is_not_blank(reason) && today <= *due_day && *due_day - today <= max_deferral_days
        },
    }
}

/// How many of the dispositions are for this finding.
fn count_dispositions(finding: u32, dispositions: &Vec<ExecFindingDisposition>) -> (r: usize)
    ensures
        r == count_dispositions_for(finding, view_each(dispositions@)),
{
    let ghost all = view_each(dispositions@);
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < dispositions.len()
        invariant
            all == view_each(dispositions@),
            count <= i <= dispositions.len(),
            count == count_dispositions_for(finding, all.take(i as int)),
        decreases dispositions.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        if dispositions[i].finding == finding {
            count += 1;
        }
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    count
}

/// How many of the findings have this id.
fn count_findings(id: u32, findings: &Vec<u32>) -> (r: usize)
    ensures
        r == count_findings_with_id(id, findings@),
{
    let mut count: usize = 0;
    let mut i: usize = 0;
    while i < findings.len()
        invariant
            count <= i <= findings.len(),
            count == count_findings_with_id(id, findings@.take(i as int)),
        decreases findings.len() - i,
    {
        proof {
            lemma_take_one_more(findings@, i as int);
        }
        if findings[i] == id {
            count += 1;
        }
        i += 1;
    }
    assert(findings@.take(i as int) =~= findings@);
    count
}

/// Each finding has exactly one disposition.
fn findings_have_one_disposition(findings: &Vec<u32>, dispositions: &Vec<ExecFindingDisposition>) -> (r: bool)
    ensures
        r == each_finding_has_one_disposition(findings@, view_each(dispositions@)),
{
    let mut valid = true;
    let mut i: usize = 0;
    while i < findings.len()
        invariant
            i <= findings.len(),
            valid == each_finding_has_one_disposition(findings@.take(i as int), view_each(dispositions@)),
        decreases findings.len() - i,
    {
        proof {
            lemma_take_one_more(findings@, i as int);
        }
        valid = valid && count_dispositions(findings[i], dispositions) == 1;
        i += 1;
    }
    assert(findings@.take(i as int) =~= findings@);
    valid
}

/// Each disposition is complete and is for exactly one of the findings.
fn dispositions_are_complete_for_one_finding(
    dispositions: &Vec<ExecFindingDisposition>,
    findings: &Vec<u32>,
    today: u32,
    max_deferral_days: u32,
) -> (r: bool)
    ensures
        r == (each_disposition_has_one_finding(view_each(dispositions@), findings@) && each_disposition_is_complete(
            view_each(dispositions@),
            today,
            max_deferral_days,
        )),
{
    let ghost all = view_each(dispositions@);
    let mut valid = true;
    let mut i: usize = 0;
    while i < dispositions.len()
        invariant
            all == view_each(dispositions@),
            i <= dispositions.len(),
            valid == (each_disposition_has_one_finding(all.take(i as int), findings@) && each_disposition_is_complete(
                all.take(i as int),
                today,
                max_deferral_days,
            )),
        decreases dispositions.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        let item = &dispositions[i];
        valid = valid && count_findings(item.finding, findings) == 1 && disposition_complete(&item.disposition, today, max_deferral_days);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    valid
}

/// The fact "repair valid": the answer settles the open block.
pub fn repair_valid(block: &ExecOpenBlock, answer: &ExecAnswer, today: u32, max_deferral_days: u32) -> (r: bool)
    ensures
        answer_to_another_phase_is_not_valid_repair(block@, answer@, today, max_deferral_days, r),
        answer_with_blank_text_is_not_valid_repair(block@, answer@, today, max_deferral_days, r),
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block@, answer@, today, max_deferral_days, r),
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block@, answer@, today, max_deferral_days, r),
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block@, answer@, today, max_deferral_days, r),
{
    let valid = answer.phase == block.phase
        && text_is_not_blank(&answer.text)
        && findings_have_one_disposition(&block.findings, &answer.dispositions)
        && dispositions_are_complete_for_one_finding(&answer.dispositions, &block.findings, today, max_deferral_days);
    proof {
        lemma_repair_valid_meets_statements(block@, answer@, today, max_deferral_days);
    }
    valid
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 3: the changed path is allowed
// ---------------------------------------------------------------------------------------------------------------------

/// The part holds a `/`.
fn part_has_slash(part: &Vec<u8>) -> (r: bool)
    ensures
        r == has_slash(part@),
{
    let mut found = false;
    let mut i: usize = 0;
    while i < part.len()
        invariant
            i <= part.len(),
            found == has_slash(part@.take(i as int)),
        decreases part.len() - i,
    {
        proof {
            lemma_take_one_more(part@, i as int);
        }
        found = found || part[i] == b'/';
        i += 1;
    }
    assert(part@.take(i as int) =~= part@);
    found
}

/// The part is a real name: not empty, not `.`, not `..`, and with no `/` in it.
pub fn part_is_name(part: &Vec<u8>) -> (r: bool)
    ensures
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part@, r),
        r == spec_part_is_name(part@),
{
    let is_dot = part.len() == 1 && part[0] == b'.';
    let is_dot_dot = part.len() == 2 && part[0] == b'.' && part[1] == b'.';
    proof {
        assert(is_dot == (part@ =~= seq![b'.']));
        assert(is_dot_dot == (part@ =~= seq![b'.', b'.']));
        lemma_part_is_name_meets_statement(part@);
    }
    part.len() > 0 && !is_dot && !is_dot_dot && !part_has_slash(part)
}

/// Each part of the path is a real name.
fn parts_are_names(path: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == each_part_is_name(view_each(path@)),
{
    let ghost all = view_each(path@);
    let mut valid = true;
    let mut i: usize = 0;
    while i < path.len()
        invariant
            all == view_each(path@),
            i <= path.len(),
            valid == each_part_is_name(all.take(i as int)),
        decreases path.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        valid = valid && part_is_name(&path[i]);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    valid
}

/// The two parts have the same bytes.
fn same_bytes(left: &Vec<u8>, right: &Vec<u8>) -> (r: bool)
    ensures
        r == (left@ == right@),
{
    if left.len() != right.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < left.len()
        invariant
            i <= left.len() == right.len(),
            forall|k: int| 0 <= k < i ==> left@[k] == right@[k],
        decreases left.len() - i,
    {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    assert(left@ =~= right@);
    true
}

/// The path has all the parts of `start` first.
fn path_starts_with(path: &Vec<Vec<u8>>, start: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == (start.len() <= path.len() && view_each(path@).take(start.len() as int) == view_each(start@)),
{
    if start.len() > path.len() {
        return false;
    }
    let ghost first = view_each(path@).take(start.len() as int);
    let mut i: usize = 0;
    while i < start.len()
        invariant
            i <= start.len() <= path.len(),
            first == view_each(path@).take(start.len() as int),
            forall|k: int| 0 <= k < i ==> #[trigger] first[k] == view_each(start@)[k],
        decreases start.len() - i,
    {
        if !same_bytes(&path[i], &start[i]) {
            assert(first[i as int] != view_each(start@)[i as int]);
            return false;
        }
        i += 1;
    }
    assert(first =~= view_each(start@));
    true
}

/// The entry is this path, or a directory that the path is below.
fn output_covers(path: &Vec<Vec<u8>>, output: &ExecAllowedOutput) -> (r: bool)
    ensures
        r == match output@ {
            AllowedOutput::File(file) => view_each(path@) == file,
            AllowedOutput::Directory(directory) => {
                &&& 0 < directory.len() < path.len()
                &&& view_each(path@).subrange(0, directory.len() as int) == directory
            },
        },
{
    assert(view_each(path@).take(path.len() as int) =~= view_each(path@));
    match output {
        ExecAllowedOutput::File(file) => path.len() == file.len() && path_starts_with(path, file),
        ExecAllowedOutput::Directory(directory) => {
            0 < directory.len() && directory.len() < path.len() && path_starts_with(path, directory)
        },
    }
}

/// The session may change this path.
pub fn path_allowed(path: &Vec<Vec<u8>>, outputs: &Vec<ExecAllowedOutput>) -> (r: bool)
    ensures
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(
            view_each(path@),
            view_each(outputs@),
            r,
        ),
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(view_each(path@), view_each(outputs@), r),
{
    let ghost all = view_each(outputs@);
    let has_only_names = path.len() > 0 && parts_are_names(path);
    let mut allowed = false;
    let mut i: usize = 0;
    while i < outputs.len()
        invariant
            all == view_each(outputs@),
            i <= outputs.len(),
            has_only_names == (path.len() > 0 && each_part_is_name(view_each(path@))),
            allowed == spec_path_allowed(view_each(path@), all.take(i as int)),
        decreases outputs.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        allowed = allowed || (has_only_names && output_covers(path, &outputs[i]));
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_path_allowed_meets_statements(view_each(path@), all);
    }
    allowed
}

// ---------------------------------------------------------------------------------------------------------------------
// Proofs
// ---------------------------------------------------------------------------------------------------------------------

/// The first `i + 1` items are the first `i` items and then item `i`.
proof fn lemma_take_one_more<T>(items: Seq<T>, i: int)
    requires
        0 <= i < items.len(),
    ensures
        items.take(i + 1).len() == i + 1,
        items.take(i + 1).last() == items[i],
        items.take(i + 1).drop_last() == items.take(i),
{
    assert(items.take(i + 1).drop_last() =~= items.take(i));
}

// The proofs below show that the decision of the spec meets the statements. They are copies of the proofs in
// `statements/facts/`, which are private to their files.

proof fn lemma_disposition_complete_meets_statement(disposition: Disposition, today: u32, max_deferral_days: u32)
    ensures
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(
            disposition,
            today,
            max_deferral_days,
            spec_disposition_complete(disposition, today, max_deferral_days),
        ),
    decreases
            match disposition {
                Disposition::Accepted => 0,
                Disposition::Rejected { clause } => clause.len(),
                Disposition::Deferred { reason, due_day } => reason.len(),
            },
{
    match disposition {
        Disposition::Accepted => {},
        Disposition::Rejected { clause } => if clause.len() > 0 {
            lemma_disposition_complete_meets_statement(
                Disposition::Rejected { clause: clause.drop_last() },
                today,
                max_deferral_days,
            );
        },
        Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
            lemma_disposition_complete_meets_statement(
                Disposition::Deferred { reason: reason.drop_last(), due_day },
                today,
                max_deferral_days,
            );
        },
    }
}

proof fn lemma_blank_text_is_refused(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_with_blank_text_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
    decreases answer.text.len(),
{
    if answer.text.len() > 0 {
        lemma_blank_text_is_refused(
            block,
            Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: answer.dispositions },
            today,
            max_deferral_days,
        );
    }
}

proof fn lemma_disposition_at_index_counts(finding: u32, dispositions: Seq<FindingDisposition>, index: int)
    requires
        0 <= index < dispositions.len(),
        dispositions[index].finding == finding,
    ensures
        count_dispositions_for(finding, dispositions) >= 1,
    decreases dispositions.len(),
{
    if index < dispositions.len() - 1 {
        lemma_disposition_at_index_counts(finding, dispositions.drop_last(), index);
    }
}

proof fn lemma_finding_at_index_counts(id: u32, findings: Seq<u32>, index: int)
    requires
        0 <= index < findings.len(),
        findings[index] == id,
    ensures
        count_findings_with_id(id, findings) >= 1,
    decreases findings.len(),
{
    if index < findings.len() - 1 {
        lemma_finding_at_index_counts(id, findings.drop_last(), index);
    }
}

/// To drop the last disposition but one changes the count by one if it is for this finding.
proof fn lemma_drop_last_disposition_but_one(finding: u32, dispositions: Seq<FindingDisposition>)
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
proof fn lemma_drop_last_finding_but_one(id: u32, findings: Seq<u32>)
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

proof fn lemma_count_in_list_of_one(x: u32, findings: Seq<u32>, dispositions: Seq<FindingDisposition>)
    ensures
        findings.len() == 1 ==> count_findings_with_id(x, findings) == if findings[0] == x { 1nat } else { 0nat },
        dispositions.len() == 1 ==> count_dispositions_for(x, dispositions) == if dispositions[0].finding == x { 1nat } else { 0nat },
{
    reveal_with_fuel(count_findings_with_id, 2);
    reveal_with_fuel(count_dispositions_for, 2);
}

proof fn lemma_findings_rule_by_index(findings: Seq<u32>, dispositions: Seq<FindingDisposition>, today: u32, max_deferral_days: u32)
    ensures
        each_finding_has_one_disposition(findings, dispositions) <==> (forall|i: int|
            0 <= i < findings.len() ==> count_dispositions_for(#[trigger] findings[i], dispositions) == 1),
    decreases findings.len(),
{
    if findings.len() > 0 {
        let rest = findings.drop_last();
        lemma_findings_rule_by_index(rest, dispositions, today, max_deferral_days);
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

proof fn lemma_dispositions_rules_by_index(dispositions: Seq<FindingDisposition>, findings: Seq<u32>, today: u32, max_deferral_days: u32)
    ensures
        each_disposition_has_one_finding(dispositions, findings) <==> (forall|j: int|
            0 <= j < dispositions.len() ==> count_findings_with_id((#[trigger] dispositions[j]).finding, findings) == 1),
        each_disposition_is_complete(dispositions, today, max_deferral_days) <==> (forall|j: int|
            0 <= j < dispositions.len() ==> spec_disposition_complete((#[trigger] dispositions[j]).disposition, today, max_deferral_days)),
    decreases dispositions.len(),
{
    if dispositions.len() > 0 {
        let rest = dispositions.drop_last();
        lemma_dispositions_rules_by_index(rest, findings, today, max_deferral_days);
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

proof fn lemma_settled_block_by_index(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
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
            lemma_settled_block_by_index(OpenBlock { phase: block.phase, findings: seq![] }, Answer { phase: answer.phase, text: answer.text.drop_last(), dispositions: seq![] }, today, max_deferral_days);
        }
    }
    if n == 0 || m == 0 {
    } else if n == 1 && m == 1 {
        lemma_count_in_list_of_one(finding, findings, dispositions);
        lemma_count_in_list_of_one(last.finding, findings, dispositions);
        assert(findings[0] == finding && dispositions[0] == last);
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if clause.len() > 0 {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                lemma_count_in_list_of_one(finding, findings, less);
                lemma_settled_block_by_index(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
                assert(less[0].finding == last.finding);
            },
            Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                lemma_count_in_list_of_one(finding, findings, less);
                lemma_settled_block_by_index(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
                assert(less[0].finding == last.finding);
            },
        }
    } else if n == 1 {
        assert(findings[0] == finding);
        if last.finding != finding {
            let kept = dispositions.drop_last();
            lemma_count_in_list_of_one(finding, findings, kept);
            if kept.len() == 1 { lemma_count_in_list_of_one(kept[0].finding, findings, kept); }
            lemma_settled_block_by_index(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < kept.len() ==> kept[j] == dispositions[j]);
        } else {
            let kept = dispositions.drop_last().drop_last().push(last);
            lemma_drop_last_disposition_but_one(finding, dispositions);
            lemma_disposition_at_index_counts(finding, kept, kept.len() - 1);
            lemma_count_in_list_of_one(finding, findings, kept);
            if kept.len() == 1 { lemma_count_in_list_of_one(kept[0].finding, findings, kept); }
            lemma_settled_block_by_index(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < m - 2 ==> kept[j] == dispositions[j]);
            assert(kept[m - 2] == dispositions[m - 1]);
        }
    } else if m == 1 {
        assert(dispositions[0] == last);
        if finding != last.finding {
            let kept = findings.drop_last();
            lemma_count_in_list_of_one(last.finding, kept, dispositions);
            if kept.len() == 1 { lemma_count_in_list_of_one(kept[0], kept, dispositions); }
            lemma_settled_block_by_index(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < kept.len() ==> kept[i] == findings[i]);
        } else {
            let kept = findings.drop_last().drop_last().push(finding);
            lemma_drop_last_finding_but_one(last.finding, findings);
            lemma_finding_at_index_counts(last.finding, kept, kept.len() - 1);
            lemma_count_in_list_of_one(last.finding, kept, dispositions);
            if kept.len() == 1 { lemma_count_in_list_of_one(kept[0], kept, dispositions); }
            lemma_settled_block_by_index(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < n - 2 ==> kept[i] == findings[i]);
            assert(kept[n - 2] == findings[n - 1]);
        }
    } else {
        if n <= m {
            let rest = findings.drop_last();
            let one = seq![finding];
            lemma_settled_block_by_index(OpenBlock { phase: block.phase, findings: rest }, answer, today, max_deferral_days);
            lemma_settled_block_by_index(OpenBlock { phase: block.phase, findings: one }, answer, today, max_deferral_days);
            assert(forall|i: int| 0 <= i < n - 1 ==> rest[i] == findings[i]);
            assert(one[0] == findings[n - 1]);
            assert forall|i: int| 0 <= i < n implies #[trigger] findings[i] == (if i < n - 1 { rest[i] } else { one[0] }) by {}
        }
        if m <= n {
            let rest = dispositions.drop_last();
            let one = seq![last];
            lemma_settled_block_by_index(block, Answer { phase: answer.phase, text: answer.text, dispositions: rest }, today, max_deferral_days);
            lemma_settled_block_by_index(block, Answer { phase: answer.phase, text: answer.text, dispositions: one }, today, max_deferral_days);
            assert(forall|j: int| 0 <= j < m - 1 ==> rest[j] == dispositions[j]);
            assert(one[0] == dispositions[m - 1]);
            assert forall|j: int| 0 <= j < m implies #[trigger] dispositions[j] == (if j < m - 1 { rest[j] } else { one[0] }) by {}
        }
    }
}

proof fn lemma_counted_finding_exists(id: u32, findings: Seq<u32>) -> (index: int)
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
        lemma_counted_finding_exists(id, findings.drop_last())
    }
}

proof fn lemma_equal_lengths_statement_is_met(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    lemma_settled_block_by_index(block, answer, today, max_deferral_days);
    lemma_findings_rule_by_index(block.findings, answer.dispositions, today, max_deferral_days);
    lemma_dispositions_rules_by_index(answer.dispositions, block.findings, today, max_deferral_days);
    if block.findings.len() == answer.dispositions.len() && answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, true) {
        assert forall|j: int| 0 <= j < answer.dispositions.len() implies spec_disposition_complete(
            (#[trigger] answer.dispositions[j]).disposition,
            today,
            max_deferral_days,
        ) by {
            let i = lemma_counted_finding_exists(answer.dispositions[j].finding, block.findings);
        }
    }
}

proof fn lemma_valid_repair_disposes_each_finding(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    requires
        each_finding_has_one_disposition(block.findings, answer.dispositions),
        each_disposition_is_complete(answer.dispositions, today, max_deferral_days),
    ensures
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, true),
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
        lemma_valid_repair_disposes_each_finding(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
        lemma_valid_repair_disposes_each_finding(OpenBlock { phase: block.phase, findings: seq![finding] }, answer, today, max_deferral_days);
    } else if dispositions.len() == 0 {
    } else if last.finding != finding {
        lemma_valid_repair_disposes_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
    } else if dispositions.len() > 1 {
        lemma_drop_last_disposition_but_one(finding, dispositions);
        let kept = dispositions.drop_last().drop_last().push(last);
        assert(kept.drop_last() =~= dispositions.drop_last().drop_last());
        assert(count_dispositions_for(finding, kept) >= 1);
        lemma_valid_repair_disposes_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: kept }, today, max_deferral_days);
    } else {
        match last.disposition {
            Disposition::Accepted => {},
            Disposition::Rejected { clause } => if !(clause.last() > 0x20) {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Rejected { clause: clause.drop_last() } }];
                reveal_with_fuel(count_dispositions_for, 2);
                lemma_valid_repair_disposes_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
            Disposition::Deferred { reason, due_day } => if !(reason.last() > 0x20) {
                let less = seq![FindingDisposition { finding: last.finding, disposition: Disposition::Deferred { reason: reason.drop_last(), due_day } }];
                reveal_with_fuel(count_dispositions_for, 2);
                lemma_valid_repair_disposes_each_finding(block, Answer { phase: answer.phase, text: answer.text, dispositions: less }, today, max_deferral_days);
            },
        }
    }
}

proof fn lemma_valid_repair_has_only_block_findings(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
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
        lemma_valid_repair_has_only_block_findings(block, Answer { phase: answer.phase, text: answer.text, dispositions: dispositions.drop_last() }, today, max_deferral_days);
        lemma_valid_repair_has_only_block_findings(block, Answer { phase: answer.phase, text: answer.text, dispositions: seq![last] }, today, max_deferral_days);
    } else if findings.len() == 0 {
    } else if finding != last.finding {
        lemma_valid_repair_has_only_block_findings(OpenBlock { phase: block.phase, findings: findings.drop_last() }, answer, today, max_deferral_days);
    } else if findings.len() > 1 {
        lemma_drop_last_finding_but_one(last.finding, findings);
        let kept = findings.drop_last().drop_last().push(finding);
        assert(count_findings_with_id(last.finding, kept) >= 1);
        lemma_valid_repair_has_only_block_findings(OpenBlock { phase: block.phase, findings: kept }, answer, today, max_deferral_days);
    }
}

/// The decision of the spec meets each statement about a valid repair.
proof fn lemma_repair_valid_meets_statements(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32)
    ensures
        answer_to_another_phase_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
        answer_with_blank_text_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
        answer_without_one_complete_disposition_for_each_finding_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
        disposition_for_finding_not_once_in_block_is_not_valid_repair(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
        answer_with_as_many_dispositions_as_findings_is_valid_exactly_when_it_settles_block(block, answer, today, max_deferral_days, spec_repair_valid(block, answer, today, max_deferral_days)),
{
    lemma_blank_text_is_refused(block, answer, today, max_deferral_days);
    lemma_equal_lengths_statement_is_met(block, answer, today, max_deferral_days);
    if spec_repair_valid(block, answer, today, max_deferral_days) {
        lemma_valid_repair_disposes_each_finding(block, answer, today, max_deferral_days);
        lemma_valid_repair_has_only_block_findings(block, answer, today, max_deferral_days);
    }
}

proof fn lemma_part_is_name_meets_statement(part: Seq<u8>)
    ensures
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part, spec_part_is_name(part)),
    decreases part.len(),
{
    reveal_with_fuel(has_slash, 4);
    if part.len() > 0 {
        lemma_part_is_name_meets_statement(part.drop_last());
    }
}

proof fn lemma_path_statement_accepts_exactly_the_allowed(path: Path, outputs: Seq<AllowedOutput>)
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
        lemma_path_statement_accepts_exactly_the_allowed(path, outputs.drop_last());
        lemma_path_statement_accepts_exactly_the_allowed(path, seq![outputs.last()]);
    } else {
        if part.len() > 1 {
            lemma_path_statement_accepts_exactly_the_allowed(seq![part.drop_last()], seq![AllowedOutput::File(seq![part.drop_last()])]);
        }
        if path.len() > 1 {
            lemma_path_statement_accepts_exactly_the_allowed(path.drop_last(), seq![AllowedOutput::File(path.drop_last())]);
        }
    }
}

proof fn lemma_allowed_path_has_only_names(path: Path, outputs: Seq<AllowedOutput>)
    requires
        path.len() > 0,
        each_part_is_name(path),
    ensures
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, true),
    decreases path.len(), path.last().len(),
{
    reveal_with_fuel(each_part_is_name, 2);
    let part = path.last();
    if part.len() > 1 && part.drop_last() != seq![b'.'] && part.drop_last() != seq![b'.', b'.'] {
        lemma_allowed_path_has_only_names(seq![part.drop_last()], outputs);
    }
    if path.len() > 1 {
        lemma_allowed_path_has_only_names(path.drop_last(), outputs);
    }
}

/// The decision of the spec meets each statement about an allowed path.
proof fn lemma_path_allowed_meets_statements(path: Path, outputs: Seq<AllowedOutput>)
    ensures
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, spec_path_allowed(path, outputs)),
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, spec_path_allowed(path, outputs)),
{
    lemma_path_statement_accepts_exactly_the_allowed(path, outputs);
    if spec_path_allowed(path, outputs) {
        lemma_allowed_path_has_only_names(path, outputs);
    }
}

} // verus!
