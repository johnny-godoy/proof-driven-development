// The facts of the review, the answer and the changed paths: three checks that decide whether an operation may move.
//
// Sources: proposal 0010 sections 1, 4, 5 and "What is proved", and `docs/method.md`, "The review loop". Where they
// differ, the proposal says what this slice does.
//
// The types hold `Seq`, so they are the mathematical view of the data. The implementation defines its own types with
// `Vec` and gives each one a view into these.
//
// Only the five checks have a name that starts with `spec_`. Each rule over a sequence is a recursion that takes the
// last item off, so `by (compute)` can evaluate every function here at a concrete input.
use vstd::prelude::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------------------------------------------------

/// The text says something: it has at least one byte that is not a space or an ASCII control character (tab, newline).
///
/// OPEN: the source asks for "the answer text", "the clause" and "a reason", and does not say whether an empty or blank
/// one counts. Here it does not count, because a blank text gives no evidence. A Unicode space (above 0x7f) does count
/// as text, because the check reads bytes.
pub open spec fn has_text(text: Seq<u8>) -> bool
    decreases text.len(),
{
    text.len() > 0 && (text.last() > 0x20 || has_text(text.drop_last()))
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 1: every finding has a disposition
// ---------------------------------------------------------------------------------------------------------------------

/// How the reviewer session of the operation ended.
pub enum ReviewEnd {
    /// No reviewer session ran.
    NoReviewer,
    /// The session ran out of time.
    TimedOut,
    /// The session ended with no result file, or with one that fails its schema.
    NoValidResult,
    /// The session gave a valid result file. `phase` is the phase of the operation in which the driver started this
    /// session. `findings` holds the id of each finding in the file.
    ValidResult { phase: u32, findings: Seq<u32> },
}

/// The fact "Every finding has a disposition".
///
/// Proposal 0010, "What is proved": it "is true exactly when the reviewer of the live phase gave a valid result with no
/// findings". Section 4: "One or more findings, an invalid result or a timeout: the fact is false".
///
/// `live_phase` is the phase that the operation is in now. A valid result of any other phase does not count, because
/// it is about another attempt.
///
/// OPEN: section 4 does not name the case in which no reviewer ran. Here the fact is false, because no reviewer "gave a
/// valid result".
pub open spec fn spec_every_finding_disposed(end: ReviewEnd, live_phase: u32) -> bool {
    match end {
        ReviewEnd::NoReviewer => false,
        ReviewEnd::TimedOut => false,
        ReviewEnd::NoValidResult => false,
        ReviewEnd::ValidResult { phase, findings } => {
            &&& phase == live_phase
            &&& findings.len() == 0
        },
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 2: the repair is valid
// ---------------------------------------------------------------------------------------------------------------------

/// The open block of the operation.
///
/// OPEN: the answer file also names its operation (proposal 0010, section 5). This check does not see that name. The
/// driver must look up the block by the operation that the answer names.
pub struct OpenBlock {
    /// The phase that the block opened. The answer must name it. It is never the phase of the review, because each step
    /// that acts opens a new phase.
    pub phase: u32,
    /// The id of each finding of the review that led to this block. The driver keeps them until an answer settles them,
    /// also when the operation blocks again before that. It is empty when something else blocked, such as a gate or a
    /// timeout.
    ///
    /// The driver numbers the findings 1, 2, 3 and so on when it reads the review, so the ids are distinct.
    pub findings: Seq<u32>,
}

/// What the owner decides about one finding (proposal 0010, section 5): "accepted, rejected with the clause that allows
/// the behavior, or deferred with a reason and a due date".
///
/// A disposition with a missing field cannot be written here, so the driver must refuse a file that has one.
pub enum Disposition {
    Accepted,
    Rejected { clause: Seq<u8> },
    /// `due_day` is the due date as a count of days from 1970-01-01.
    Deferred { reason: Seq<u8>, due_day: u32 },
}

/// One disposition, for one finding.
pub struct FindingDisposition {
    pub finding: u32,
    pub disposition: Disposition,
}

/// The parsed answer of the owner.
pub struct Answer {
    /// The phase of the block that the owner answers.
    pub phase: u32,
    pub text: Seq<u8>,
    pub dispositions: Seq<FindingDisposition>,
}

/// The disposition is complete: it has all the content that proposal 0010, section 5, asks for.
///
/// Method, "The review loop": "The due date is at most the limit that `pdd.toml` sets". That limit is
/// `max_deferral_days`, a number of days after today.
///
/// `today` is the current day in the time zone of the owner, which `pdd.toml` gives, not in UTC. It uses the same count
/// as `due_day`. The driver hands in `today` and `max_deferral_days`.
///
/// OPEN: the source does not say whether a due date in the past is complete. Here it is not, because the deferral would
/// be overdue at once.
///
/// OPEN: both ends of the range of due dates are accepted. A due date of today is complete, because the date has not
/// passed ("When the due date passes"). A due date exactly `max_deferral_days` after today is complete too ("at most").
pub open spec fn spec_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Accepted => true,
        Disposition::Rejected { clause } => has_text(clause),
        Disposition::Deferred { reason, due_day } => {
            &&& has_text(reason)
            &&& today <= due_day
            // The subtraction is in `int`, so it cannot overflow.
            &&& due_day - today <= max_deferral_days
        },
    }
}

/// How many of these dispositions are for this finding.
pub open spec fn count_dispositions_for(finding: u32, dispositions: Seq<FindingDisposition>) -> nat
    decreases dispositions.len(),
{
    if dispositions.len() == 0 {
        0
    } else {
        count_dispositions_for(finding, dispositions.drop_last()) + if dispositions.last().finding == finding {
            1nat
        } else {
            0nat
        }
    }
}

/// How many of these findings have this id.
pub open spec fn count_findings_with_id(id: u32, findings: Seq<u32>) -> nat
    decreases findings.len(),
{
    if findings.len() == 0 {
        0
    } else {
        count_findings_with_id(id, findings.drop_last()) + if findings.last() == id {
            1nat
        } else {
            0nat
        }
    }
}

/// Each of these findings has exactly one disposition.
///
/// OPEN: two dispositions for one finding are invalid even when they are equal.
pub open spec fn each_finding_has_one_disposition(findings: Seq<u32>, dispositions: Seq<FindingDisposition>) -> bool
    decreases findings.len(),
{
    findings.len() == 0 || {
        &&& count_dispositions_for(findings.last(), dispositions) == 1
        &&& each_finding_has_one_disposition(findings.drop_last(), dispositions)
    }
}

/// Each of these dispositions is for exactly one of the findings.
///
/// OPEN: the source does not say what a disposition for a finding outside the block does. Here the count is 0, and the
/// answer is invalid, because the owner answered something that this block did not ask.
///
/// OPEN: the source does not say that finding ids are distinct. Here a block that repeats an id has no valid answer:
/// the count is 2, because one disposition would then answer two findings. The driver numbers the findings 1, 2, 3 and
/// so on, so such a block does not occur.
pub open spec fn each_disposition_has_one_finding(dispositions: Seq<FindingDisposition>, findings: Seq<u32>) -> bool
    decreases dispositions.len(),
{
    dispositions.len() == 0 || {
        &&& count_findings_with_id(dispositions.last().finding, findings) == 1
        &&& each_disposition_has_one_finding(dispositions.drop_last(), findings)
    }
}

/// Each of these dispositions is complete.
pub open spec fn each_disposition_is_complete(
    dispositions: Seq<FindingDisposition>,
    today: u32,
    max_deferral_days: u32,
) -> bool
    decreases dispositions.len(),
{
    dispositions.len() == 0 || {
        &&& spec_disposition_complete(dispositions.last().disposition, today, max_deferral_days)
        &&& each_disposition_is_complete(dispositions.drop_last(), today, max_deferral_days)
    }
}

/// The fact "Repair valid".
///
/// Proposal 0010, "What is proved": it "is true exactly when the answer names the open block and gives each of its
/// findings exactly one complete disposition".
///
/// OPEN: the source does not describe the answer to a block with no findings. Here it needs the phase and the text and
/// no disposition, so the owner can answer a block that a gate or a timeout caused.
///
/// OPEN: the answer text is required even when each finding has a disposition. Section 5 lists "the answer text" as a
/// part of the file, but "What is proved" does not mention it.
///
/// The driver runs this check before it hands the event "Answer or repair applied" to the state machine. When the check
/// is false, the driver reports the mistake and hands over no event, so a wrong file changes nothing. When it is true,
/// the driver tags the event with `answer.phase`.
///
/// See `spec_disposition_complete` for `today` and `max_deferral_days`.
pub open spec fn spec_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    // "names the open block". Section 5: "an answer to an old block is dropped".
    &&& answer.phase == block.phase
    // Section 5: the answer file has "the answer text". See the OPEN note of `has_text`.
    &&& has_text(answer.text)
    // "gives each of its findings exactly one" disposition.
    &&& each_finding_has_one_disposition(block.findings, answer.dispositions)
    // "its findings": the answer has no disposition for anything else.
    &&& each_disposition_has_one_finding(answer.dispositions, block.findings)
    // "complete".
    &&& each_disposition_is_complete(answer.dispositions, today, max_deferral_days)
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 3: the changed path is allowed
// ---------------------------------------------------------------------------------------------------------------------

/// A path, as its parts from the root of the repository: `driver/src/a.rs` is `[driver, src, a.rs]`.
///
/// The driver splits the raw bytes of a path at each `/` and keeps every part, the empty ones too. So `/etc` is
/// `["", etc]`, `a//b` is `[a, "", b]`, and `a/` is `[a, ""]`. It does not resolve `.` or `..`, and it does not change
/// upper or lower case.
pub type Path = Seq<Seq<u8>>;

/// One entry of `outputs` in the operation file.
///
/// OPEN: the source does not say how an entry shows that it is a directory. Here the final `/` shows it, as in the
/// example `outputs = ["driver/"]`. The driver removes that one `/`, then splits: `driver/` is `Directory([driver])`.
/// An entry with no final `/` is a `File`. The entry `/` leaves an empty text, which splits into one empty part, so it
/// is `Directory([""])`. The driver never makes an entry with no parts.
///
/// The driver refuses an entry with a part that is not a name (`spec_part_is_name`) when it reads the operation file,
/// before a session starts.
pub enum AllowedOutput {
    File(Path),
    Directory(Path),
}

/// The part holds a `/`.
pub open spec fn has_slash(part: Seq<u8>) -> bool
    decreases part.len(),
{
    part.len() > 0 && (part.last() == b'/' || has_slash(part.drop_last()))
}

/// The part is a real name: not empty, not `.`, not `..`, and with no `/` in it (a `/` means that the split was wrong).
///
/// OPEN: the source does not mention `..`, `.` or an empty part. Here a path with one of them is never allowed, even
/// when it would resolve to an allowed place. An absolute path starts with an empty part, so it is never allowed
/// either.
pub open spec fn spec_part_is_name(part: Seq<u8>) -> bool {
    &&& part.len() > 0
    &&& part != seq![b'.']
    &&& part != seq![b'.', b'.']
    &&& !has_slash(part)
}

/// Each part of the path is a real name.
pub open spec fn each_part_is_name(path: Path) -> bool
    decreases path.len(),
{
    path.len() == 0 || (spec_part_is_name(path.last()) && each_part_is_name(path.drop_last()))
}

/// The session may change this path: the last entry of `outputs` allows it, or an earlier one does.
///
/// Proposal 0010, "What is proved": "A changed path is allowed exactly when it is in `outputs` or below a directory of
/// it". Section 1: "A change outside `outputs` makes the result invalid". The driver asks this for each changed path.
///
/// The changed paths are all paths that differ between the base commit of the operation (not the start of the last
/// attempt) and the candidate commit. The driver lists them with no rename detection, so a rename is a delete and an
/// add, and both paths are checked. It takes the raw bytes of each path, not the quoted form that git prints.
///
/// The driver refuses each change that adds or changes a symbolic link or a submodule, wherever it is. This check sees
/// only the path of the link, not where it points.
///
/// OPEN: the source does not mention an empty path. Here it is never allowed.
///
/// OPEN: a directory entry allows what is below it, not the path of the directory itself. A change at that path means
/// that a file or a symbolic link replaced the directory.
///
/// OPEN: no entry allows the whole repository. An entry with `.`, `..` or an empty part allows nothing, because an
/// allowed path never has such a part; `/` and `./` are such entries. A directory entry with no parts, which the driver
/// does not make, allows nothing either.
pub open spec fn spec_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool
    decreases outputs.len(),
{
    &&& path.len() > 0
    &&& each_part_is_name(path)
    &&& outputs.len() > 0
    &&& {
        ||| match outputs.last() {
            // "in `outputs`".
            AllowedOutput::File(file) => path == file,
            // "below a directory of it": the path has all the parts of the directory first, and at least one part more.
            // Whole parts are compared, so `driver-old/a.rs` is not below `driver`.
            AllowedOutput::Directory(directory) => {
                &&& 0 < directory.len() < path.len()
                &&& path.subrange(0, directory.len() as int) == directory
            },
        }
        ||| spec_path_allowed(path, outputs.drop_last())
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: every finding has a disposition
// ---------------------------------------------------------------------------------------------------------------------

// In each case, the live phase is 3.

// Proposal 0010, section 4: "No findings and a valid result: the fact "every finding has a disposition" is true".
proof fn golden_valid_review_with_no_findings_is_disposed() {
    assert(spec_every_finding_disposed(ReviewEnd::ValidResult { phase: 3, findings: seq![] }, 3)) by (compute);
}

// Proposal 0010, section 4: "One or more findings, an invalid result or a timeout: the fact is false".
proof fn golden_review_with_one_finding_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::ValidResult { phase: 3, findings: seq![1] }, 3)) by (compute);
}

// Proposal 0010, section 4: "One or more findings, an invalid result or a timeout: the fact is false".
proof fn golden_review_with_two_findings_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::ValidResult { phase: 3, findings: seq![1, 2] }, 3)) by (compute);
}

// Proposal 0010, section 4: "an invalid result or a timeout: the fact is false".
proof fn golden_invalid_review_result_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::NoValidResult, 3)) by (compute);
}

// Proposal 0010, section 4: "a timeout: the fact is false".
proof fn golden_review_timeout_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::TimedOut, 3)) by (compute);
}

// Proposal 0010, "What is proved": "gave a valid result". OPEN: no reviewer.
proof fn golden_no_reviewer_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::NoReviewer, 3)) by (compute);
}

// Proposal 0010, "What is proved": "the reviewer of the live phase". The result is from an earlier phase.
proof fn golden_valid_review_of_older_phase_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::ValidResult { phase: 2, findings: seq![] }, 3)) by (compute);
}

// Proposal 0010, "What is proved": "the reviewer of the live phase". A later phase is not the live phase either.
proof fn golden_valid_review_of_later_phase_is_not_disposed() {
    assert(!spec_every_finding_disposed(ReviewEnd::ValidResult { phase: 4, findings: seq![] }, 3)) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: the disposition is complete
// ---------------------------------------------------------------------------------------------------------------------

// Where a case does not say otherwise, today is day 100 and the limit of a deferral is 30 days.

// Proposal 0010, section 5: "one disposition for each review finding: accepted".
proof fn golden_accepted_finding_is_complete() {
    assert(spec_disposition_complete(Disposition::Accepted, 100, 30)) by (compute);
}

// Proposal 0010, section 5: "rejected with the clause that allows the behavior".
proof fn golden_rejected_with_clause_is_complete() {
    assert(spec_disposition_complete(Disposition::Rejected { clause: seq![b'o', b'k'] }, 100, 30)) by (compute);
}

// Proposal 0010, section 5: "rejected with the clause". OPEN: an empty clause.
proof fn golden_rejected_with_empty_clause_is_not_complete() {
    assert(!spec_disposition_complete(Disposition::Rejected { clause: seq![] }, 100, 30)) by (compute);
}

// Proposal 0010, section 5: "rejected with the clause". OPEN: a blank clause.
proof fn golden_rejected_with_blank_clause_is_not_complete() {
    assert(!spec_disposition_complete(Disposition::Rejected { clause: seq![b' ', b'\n'] }, 100, 30)) by (compute);
}

// Proposal 0010, section 5: "deferred with a reason and a due date".
proof fn golden_deferred_with_reason_and_future_date_is_complete() {
    assert(spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 101 },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "deferred with a reason". OPEN: an empty reason.
proof fn golden_deferred_with_empty_reason_is_not_complete() {
    assert(!spec_disposition_complete(Disposition::Deferred { reason: seq![], due_day: 101 }, 100, 30)) by (compute);
}

// Method, "The review loop": "When the due date passes". OPEN: a due date of today.
proof fn golden_deferred_until_today_is_complete() {
    assert(spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 100 },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "When the due date passes". OPEN: a due date in the past.
proof fn golden_deferred_until_yesterday_is_not_complete() {
    assert(!spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 99 },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". OPEN: a due date at the limit.
proof fn golden_deferred_until_limit_is_complete() {
    assert(spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 130 },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit".
proof fn golden_deferred_until_day_after_limit_is_not_complete() {
    assert(!spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 131 },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". A limit of 0 days accepts only today.
proof fn golden_deferred_until_today_with_limit_zero_is_complete() {
    assert(spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 100 },
        100,
        0,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". A limit of 0 days accepts only today.
proof fn golden_deferred_until_tomorrow_with_limit_zero_is_not_complete() {
    assert(!spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 101 },
        100,
        0,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". `today` plus the limit exceeds the largest `u32`.
proof fn golden_deferred_until_largest_day_is_complete() {
    assert(spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 0xffff_ffff },
        0xffff_fff0,
        30,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". The due day is the largest `u32`.
proof fn golden_deferred_until_day_after_limit_near_largest_day_is_not_complete() {
    assert(!spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 0xffff_ffff },
        0xffff_fff0,
        14,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". The days do not wrap around to 0.
proof fn golden_deferred_until_small_day_near_largest_day_is_not_complete() {
    assert(!spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 5 },
        0xffff_fff0,
        30,
    )) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: the repair is valid
// ---------------------------------------------------------------------------------------------------------------------

// Where a case does not say otherwise, today is day 100 and the limit of a deferral is 30 days.

// Proposal 0010, section 5: "one disposition for each review finding: accepted".
proof fn golden_accepted_finding_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "rejected with the clause that allows the behavior".
proof fn golden_rejected_with_clause_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Rejected { clause: seq![b'o', b'k'] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "rejected with the clause". OPEN: an empty clause.
proof fn golden_rejected_with_empty_clause_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Rejected { clause: seq![] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "rejected with the clause". OPEN: a blank clause.
proof fn golden_rejected_with_blank_clause_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Rejected { clause: seq![b' ', b'\n'] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "deferred with a reason and a due date".
proof fn golden_deferred_with_reason_and_future_date_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition {
                    finding: 7,
                    disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 101 },
                },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "deferred with a reason". OPEN: an empty reason.
proof fn golden_deferred_with_empty_reason_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Deferred { reason: seq![], due_day: 101 } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "When the due date passes". OPEN: a due date of today.
proof fn golden_deferred_until_today_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition {
                    finding: 7,
                    disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 100 },
                },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "When the due date passes". OPEN: a due date in the past.
proof fn golden_deferred_until_yesterday_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition {
                    finding: 7,
                    disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 99 },
                },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "an answer to an old block is dropped".
proof fn golden_answer_to_old_phase_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 2, text: seq![b'o', b'k'], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "the answer names the open block". A later phase is not the open block either.
proof fn golden_answer_to_later_phase_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 4, text: seq![b'o', b'k'], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "the answer text". OPEN: an empty text.
proof fn golden_empty_answer_text_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 3, text: seq![], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "the answer text". OPEN: a blank text.
proof fn golden_blank_answer_text_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 3, text: seq![b' ', b'\n'], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5. OPEN: a block with no findings needs only the phase and the text.
proof fn golden_text_alone_answers_block_with_no_findings() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "each of its findings exactly one". The order of the dispositions is free.
proof fn golden_two_findings_answered_in_other_order_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 8, disposition: Disposition::Accepted },
                FindingDisposition { finding: 7, disposition: Disposition::Rejected { clause: seq![b'o', b'k'] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "each of its findings". Finding 8 has no disposition.
proof fn golden_finding_without_disposition_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "exactly one". OPEN: two equal dispositions for one finding.
proof fn golden_two_dispositions_for_one_finding_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "complete". One incomplete disposition spoils an answer that is otherwise complete.
proof fn golden_one_incomplete_disposition_of_two_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 8, disposition: Disposition::Rejected { clause: seq![] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "its findings". OPEN: finding 9 is not in the block.
proof fn golden_disposition_for_unknown_finding_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 9, disposition: Disposition::Accepted },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "each of its findings". OPEN: the block has two findings with the id 7.
proof fn golden_block_that_repeats_finding_id_has_no_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "the answer text". OPEN: the text is empty, and each finding has a complete disposition.
proof fn golden_empty_answer_text_with_complete_dispositions_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![],
            dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". OPEN: a due date at the limit.
proof fn golden_deferred_until_limit_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition {
                    finding: 7,
                    disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 130 },
                },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Method, "The review loop": "The due date is at most the limit". The rest of the answer is valid.
proof fn golden_deferred_until_day_after_limit_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition {
                    finding: 8,
                    disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 131 },
                },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, section 5: "After a valid answer the operation goes to Ready". The first answer forgets finding 8 and
// is refused. The block keeps its phase and its findings, so the corrected answer is valid.
proof fn golden_corrected_answer_after_refused_answer_is_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 8, disposition: Disposition::Accepted },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "names the open block and gives each of its findings exactly one". The operation
// blocked again before an answer settled the findings: the block has a new phase and the same findings.
proof fn golden_answer_to_second_block_with_same_findings_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 4, findings: seq![7, 8] },
        Answer {
            phase: 4,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 8, disposition: Disposition::Accepted },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Proposal 0010, "What is proved": "each of its findings". The text alone does not settle the findings that the second
// block keeps.
proof fn golden_text_alone_does_not_answer_second_block_with_same_findings() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 4, findings: seq![7, 8] },
        Answer {
            phase: 4,
            text: seq![b'o', b'k'],
            dispositions: seq![],
        },
        100,
        30,
    )) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: the part is a name
// ---------------------------------------------------------------------------------------------------------------------

// Proposal 0010, "What is proved": a changed path. `src` is an ordinary name.
proof fn golden_ordinary_part_is_name() {
    assert(spec_part_is_name(seq![b's', b'r', b'c'])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. `.a` starts with a dot and is an ordinary name.
proof fn golden_hidden_file_part_is_name() {
    assert(spec_part_is_name(seq![b'.', b'a'])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. `...` is an ordinary name; only `.` and `..` are special.
proof fn golden_three_dots_part_is_name() {
    assert(spec_part_is_name(seq![b'.', b'.', b'.'])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. OPEN: the part `.`.
proof fn golden_dot_part_is_not_name() {
    assert(!spec_part_is_name(seq![b'.'])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. OPEN: the part `..`.
proof fn golden_dot_dot_part_is_not_name() {
    assert(!spec_part_is_name(seq![b'.', b'.'])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. OPEN: an empty part.
proof fn golden_empty_part_is_not_name() {
    assert(!spec_part_is_name(seq![])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. OPEN: `a/b` is two parts that were not split.
proof fn golden_part_with_slash_is_not_name() {
    assert(!spec_part_is_name(seq![b'a', b'/', b'b'])) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: the changed path is allowed
// ---------------------------------------------------------------------------------------------------------------------

// Proposal 0010, "What is proved": "below a directory of it". `driver/src/a.rs` is two levels below `driver/`.
proof fn golden_path_below_directory_is_allowed() {
    assert(spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b's', b'r', b'c'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Proposal 0010, "What is proved": "in `outputs`".
proof fn golden_listed_file_is_allowed() {
    assert(spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::File(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']])],
    )) by (compute);
}

// Proposal 0010, section 1: `outputs` lists the paths. The second entry allows the path when the first does not.
proof fn golden_second_output_allows_path() {
    assert(spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![
            AllowedOutput::File(seq![seq![b's', b'r', b'c']]),
            AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']]),
        ],
    )) by (compute);
}

// Proposal 0010, section 1: `outputs` lists the paths. The first entry allows the path when the second does not.
proof fn golden_first_output_allows_path() {
    assert(spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![
            AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']]),
            AllowedOutput::File(seq![seq![b's', b'r', b'c']]),
        ],
    )) by (compute);
}

// Proposal 0010, "What is proved": "below a directory". `driver-old/a.rs` only starts with the same letters.
proof fn golden_directory_with_same_prefix_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r', b'-', b'o', b'l', b'd'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Proposal 0010, "What is proved": "below a directory". `src/driver/a.rs` has the directory at another level.
proof fn golden_directory_name_deeper_in_path_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b's', b'r', b'c'], seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Proposal 0010, section 1: "A change outside `outputs` makes the result invalid". `driver/src` is not `driver/a.rs`.
proof fn golden_file_next_to_listed_file_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b's', b'r', b'c']],
        seq![AllowedOutput::File(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']])],
    )) by (compute);
}

// Proposal 0010, "What is proved": "below a directory". OPEN: `driver/a.rs` has no final `/`, so it is a file.
proof fn golden_path_below_listed_file_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's'], seq![b's', b'r', b'c']],
        seq![AllowedOutput::File(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']])],
    )) by (compute);
}

// Proposal 0010, "What is proved": "below a directory". OPEN: a file or a link that replaces the directory `driver/`.
proof fn golden_path_of_directory_itself_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Proposal 0010, section 1: "A change outside `outputs`". With no outputs, each change is outside.
proof fn golden_empty_outputs_allow_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']],
        seq![],
    )) by (compute);
}

// OPEN: `driver/../src` leaves the directory.
proof fn golden_path_with_dot_dot_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'.', b'.'], seq![b's', b'r', b'c']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// OPEN: `driver/./a.rs` stays in the directory, and is not allowed.
proof fn golden_path_with_dot_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'.'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// OPEN: `driver//a.rs` has an empty part.
proof fn golden_path_with_empty_part_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// OPEN: the absolute path `/driver/a.rs`, even when `outputs` lists the same absolute path.
proof fn golden_absolute_path_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![], seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::File(seq![seq![], seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']])],
    )) by (compute);
}

// OPEN: the empty path as no parts, even when `outputs` lists it.
proof fn golden_path_with_no_parts_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![],
        seq![AllowedOutput::File(seq![])],
    )) by (compute);
}

// OPEN: the empty path as one empty part, even when `outputs` lists it.
proof fn golden_path_of_one_empty_part_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![]],
        seq![AllowedOutput::File(seq![seq![]])],
    )) by (compute);
}

// OPEN: a part that holds `/` means that the driver split the path wrongly: here `/a.rs` is one part.
proof fn golden_part_with_slash_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'/', b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// OPEN: the output `/` is a directory with one empty part. It does not mean the whole repository, and allows nothing.
proof fn golden_root_directory_allows_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![]])],
    )) by (compute);
}

// OPEN: a directory with no parts allows nothing. The driver does not make this value.
proof fn golden_directory_with_no_parts_allows_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![])],
    )) by (compute);
}

// OPEN: the output `./` does not mean the whole repository, and allows nothing.
proof fn golden_dot_directory_allows_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'.']])],
    )) by (compute);
}

} // verus!
