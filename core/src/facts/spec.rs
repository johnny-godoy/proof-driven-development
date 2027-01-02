// The facts of the review, the answer and the changed paths: checks that decide whether an operation may move.
//
// Sources: proposal 0026, decision 0009, proposal 0010 sections 1, 4, 5 and "What is proved", and the method, "The review
// loop". Where they differ, this is also their order: proposal 0026 is the newest, and the owner accepted it.
//
// The types hold `Seq`, so they are the mathematical view of the data. The implementation defines its own types with
// `Vec` and gives each one a view into these.
//
// Only the six checks have a name that starts with `spec_`. Each rule over a sequence is a recursion that takes the
// last item off, so `by (compute)` can evaluate every function here at a concrete input.
use vstd::prelude::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------------------------------------------------

/// The text says something: it has at least one byte that is not a space or an ASCII control character (tab, newline).
///
/// Decision 0009: "A blank text counts as a missing text". This holds for the answer text, the clause and the reason. A
/// Unicode space (above 0x7f) does count as text, because the check reads bytes.
pub open spec fn has_text(text: Seq<u8>) -> bool
    decreases text.len(),
{
    text.len() > 0 && (text.last() > 0x20 || has_text(text.drop_last()))
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 1: every finding has a disposition
// ---------------------------------------------------------------------------------------------------------------------

/// Where one finding stands now.
///
/// A new finding is `Open` when the reviewer calls it serious, and `Noted` when the reviewer calls it small (proposal
/// 0026, part 2).
#[derive(Clone, Copy)]
pub enum Standing {
    /// Small: "A small finding stops nothing. The pull request lists it".
    Noted,
    /// Serious, and nothing settles it: it has no decision, or the check says that the fix is not right.
    Open,
    /// The owner accepted it, and no check of the fix ended after that.
    Accepted,
    /// The owner rejected it, with a clause.
    Rejected,
    /// The owner postponed it, with a reason and an allowed date.
    Postponed,
    /// A check after the decision says that it is fixed.
    Fixed,
}

/// What can change where a finding stands.
#[derive(Clone, Copy)]
pub enum FindingEvent {
    /// The owner decides it. The driver hands in only a complete decision (`spec_disposition_complete`).
    OwnerAccepts,
    OwnerRejects,
    OwnerPostpones,
    /// The session that checks the fixes answers "Is each accepted finding fixed?".
    CheckSaysFixed,
    CheckSaysNotFixed,
}

/// Where the finding stands after the event.
///
/// Proposal 0026, "When a task is finished": "The check says "not fixed", and you postponed or rejected that finding
/// after it", so the last decision counts. Part 3: the check "gets the accepted findings", so what it says changes only
/// a finding that was accepted. A later check can look at a fix again, so `Fixed` can become `Open`.
pub open spec fn spec_standing_after(standing: Standing, event: FindingEvent) -> Standing {
    match event {
        FindingEvent::OwnerAccepts => Standing::Accepted,
        FindingEvent::OwnerRejects => Standing::Rejected,
        FindingEvent::OwnerPostpones => Standing::Postponed,
        FindingEvent::CheckSaysFixed => match standing {
            Standing::Accepted => Standing::Fixed,
            _ => standing,
        },
        FindingEvent::CheckSaysNotFixed => match standing {
            Standing::Accepted => Standing::Open,
            Standing::Fixed => Standing::Open,
            _ => standing,
        },
    }
}

/// How one session that reads the work ended: a reviewer, or the session that checks the fixes.
#[derive(Clone, Copy)]
pub enum SessionEnd {
    Valid,
    /// The session ran out of time.
    TimedOut,
    /// The session ended with no result file, or with one that fails its schema.
    NoValidResult,
}

/// What is known about the review of the work.
pub enum Review {
    /// No reviewer session started: the repository has no reviewer file, or the command does not start. A session that
    /// started is never `NoReviewer`, whatever its end.
    NoReviewer,
    /// Sessions read the work. `sessions` holds the last end of each reviewer, and of the last check of the fixes when
    /// there was one. `version` names the work that they read, all changes up to the last one. `findings` holds where
    /// each finding stands, of the reviewers and of each check.
    Read { sessions: Seq<SessionEnd>, version: Seq<u8>, findings: Seq<Standing> },
}

/// Each session gave a valid result. "One of the three has no valid result: No".
pub open spec fn each_session_is_valid(sessions: Seq<SessionEnd>) -> bool
    decreases sessions.len(),
{
    sessions.len() > 0 ==> sessions.last() == SessionEnd::Valid && each_session_is_valid(sessions.drop_last())
}

/// Nothing waits for a decision or for a check.
pub open spec fn each_finding_is_settled(findings: Seq<Standing>) -> bool
    decreases findings.len(),
{
    findings.len() > 0 ==> {
        &&& match findings.last() {
            Standing::Open => false,
            Standing::Accepted => false,
            _ => true,
        }
        &&& each_finding_is_settled(findings.drop_last())
    }
}

/// The fact "Every finding has a disposition": the table "When a task is finished" of proposal 0026.
///
/// `work` names the work as it is now. The driver leaves the task files that pdd wrote for postponed findings out of both
/// names: "The only change since the review is the task files that pdd wrote for postponed findings: Yes". Any other change
/// gives another name: "A review or a check is about another version, with a change that nobody checked: No".
///
/// Decision 0009: "With no reviewer there are no findings, so the operation may become Done". The driver says plainly
/// that nobody reviewed the change.
pub open spec fn spec_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& sessions.len() > 0
            &&& each_session_is_valid(sessions)
            &&& version == work
            &&& each_finding_is_settled(findings)
        },
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 2: the repair is valid
// ---------------------------------------------------------------------------------------------------------------------

/// The open block of the operation.
///
/// The answer file also names its operation (proposal 0010, section 5). This check does not see that name. Decision
/// 0009: "The driver, not the proved check, matches the operation name in the answer". The driver must look up the
/// block by the operation that the answer names.
pub struct OpenBlock {
    /// The phase that the block opened. The answer must name it. It is never the phase of the review, because each step
    /// that acts opens a new phase.
    pub phase: u32,
    /// The id of each finding of the review that led to this block. The driver keeps them until an answer settles them,
    /// also when the operation blocks again before that. It is empty when something else blocked, such as a gate or a
    /// timeout.
    ///
    /// An id can occur more than once, when a review uses one finding number twice.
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
    /// The answer text. It is empty when the file has none.
    pub text: Seq<u8>,
    pub dispositions: Seq<FindingDisposition>,
}

/// The disposition is complete: it has all the content that proposal 0010, section 5, asks for.
///
/// Method, "The review loop": "The due date is at most the limit that `pdd.toml` sets". That limit is
/// `max_deferral_days`, a number of days after today.
///
/// `today` is the current day in the time zone of the owner, which `pdd.toml` gives, not in UTC (decision 0009). It
/// uses the same count as `due_day`. The driver hands in `today` and `max_deferral_days`.
///
/// Decision 0009: "A deferral is due today or later, and not after the limit in pdd.toml". Both end days are accepted.
/// A due date in the past is not complete.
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

/// Each of these dispositions that is for this finding is complete. The others are ignored.
pub open spec fn each_disposition_for_finding_is_complete(
    finding: u32,
    dispositions: Seq<FindingDisposition>,
    today: u32,
    max_deferral_days: u32,
) -> bool
    decreases dispositions.len(),
{
    dispositions.len() == 0 || {
        &&& {
            ||| dispositions.last().finding != finding
            ||| spec_disposition_complete(dispositions.last().disposition, today, max_deferral_days)
        }
        &&& each_disposition_for_finding_is_complete(finding, dispositions.drop_last(), today, max_deferral_days)
    }
}

/// Each of these findings has exactly one disposition, and that disposition is complete.
///
/// Decision 0009: "Two decisions for one finding make the answer invalid", also when they are equal.
///
/// Decision 0009: "One decision for a repeated number settles every finding with that number". Each finding looks up
/// its id alone, so two findings with one id share one disposition.
pub open spec fn each_finding_has_one_complete_disposition(
    findings: Seq<u32>,
    dispositions: Seq<FindingDisposition>,
    today: u32,
    max_deferral_days: u32,
) -> bool
    decreases findings.len(),
{
    findings.len() == 0 || {
        &&& count_dispositions_for(findings.last(), dispositions) == 1
        &&& each_disposition_for_finding_is_complete(findings.last(), dispositions, today, max_deferral_days)
        &&& each_finding_has_one_complete_disposition(findings.drop_last(), dispositions, today, max_deferral_days)
    }
}

/// The fact "Repair valid".
///
/// Proposal 0010, "What is proved": it "is true exactly when the answer names the open block and gives each of its
/// findings exactly one complete disposition".
///
/// Decision 0009: "The text is needed only when the block has no findings". So the owner answers a block that a gate or
/// a timeout caused with the phase and a text.
///
/// Decision 0009, on a disposition for a finding that the block does not have: it is ignored. It never makes the answer
/// valid or invalid, complete or not. The driver prints a warning for each disposition that is ignored.
///
/// The driver runs this check before it hands the event "Answer or repair applied" to the state machine. When the check
/// is false for an answer to the open block, the driver reports the mistake and hands over no event, so a wrong file
/// changes nothing (decision 0009). In every other case the driver tags the event with `answer.phase`, so the event filter
/// (unit 4) drops an answer to an older block.
///
/// Rules of the method on deferrals that no check covers yet: a finding is deferred at most once, each area has a limit of
/// open deferrals, and a deferral can wait on a node of the plan. The driver keeps no list of deferrals in this slice.
///
/// See `spec_disposition_complete` for `today` and `max_deferral_days`.
pub open spec fn spec_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    // "names the open block". Section 5: "an answer to an old block is dropped".
    &&& answer.phase == block.phase
    // Decision 0009: "The text is needed only when the block has no findings".
    &&& block.findings.len() > 0 || has_text(answer.text)
    // "gives each of its findings exactly one complete disposition".
    &&& each_finding_has_one_complete_disposition(block.findings, answer.dispositions, today, max_deferral_days)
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
/// Decision 0009: "The driver checks on disk whether an entry is a directory". The driver looks at the base commit of
/// the operation. An entry is a `Directory` when that commit has a directory there, with or without a final `/`, and a
/// `File` when it has a file there. The final `/` decides only for a path that does not exist yet: with it the entry is
/// a `Directory`, without it a `File`. An entry that ends in `/` but names a file is an error at the start.
///
/// The driver removes one final `/`, if there is one, then splits: `driver/` and `driver` are both `[driver]`. The
/// entry `/` leaves an empty text, which splits into one empty part, so it is `Directory([""])`. The driver never makes
/// an entry with no parts.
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
/// Decision 0009: "A path with .. or . or an empty part is never allowed", even when it would resolve to an allowed
/// place. An absolute path starts with an empty part, so it is never
/// allowed either.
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
/// Decision 0009, on a symbolic link or a submodule: "Allow them inside the allowed directories". It follows the same
/// path rule as a file. This check sees only its own path, not where it points.
///
/// An empty path is never allowed: it has no parts, or one empty part (decision 0009).
///
/// Decision 0009: "A directory entry allows what is inside, not the directory path itself". A change at that path means
/// that a file, a symbolic link or a submodule replaced the directory.
///
/// Decision 0009: "No entry can allow the whole repository". An entry with `.`, `..` or an empty part allows nothing,
/// because an allowed path never has such a part; `/` and `./` are such entries. A directory entry with no parts, which
/// the driver does not make, allows nothing either.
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

// Each case is a row of the table "When a task is finished" of proposal 0026. The work has the name `seq![1]`.

// "No reviewer could start, because the project has none (decision 0009): Yes".
proof fn golden_no_reviewer_is_disposed() {
    assert(spec_every_finding_disposed(Review::NoReviewer, seq![1u8])) by (compute);
}

// "All three gave a valid result, with no finding or only small ones: Yes".
proof fn golden_three_valid_reviews_with_no_finding_or_small_ones_are_disposed() {
    assert(spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid, SessionEnd::Valid, SessionEnd::Valid], version: seq![1u8], findings: seq![] }, seq![1u8])) by (compute);
    assert(spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid, SessionEnd::Valid, SessionEnd::Valid], version: seq![1u8], findings: seq![Standing::Noted, Standing::Noted] }, seq![1u8])) by (compute);
}

// "One of the three has no valid result: No".
proof fn golden_one_reviewer_without_a_valid_result_is_not_disposed() {
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::TimedOut, SessionEnd::Valid, SessionEnd::Valid], version: seq![1u8], findings: seq![] }, seq![1u8])) by (compute);
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid, SessionEnd::NoValidResult, SessionEnd::Valid], version: seq![1u8], findings: seq![] }, seq![1u8])) by (compute);
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![], version: seq![1u8], findings: seq![] }, seq![1u8])) by (compute);
}

// "A serious finding has no decision: No".
proof fn golden_serious_finding_without_a_decision_is_not_disposed() {
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![Standing::Open, Standing::Noted] }, seq![1u8])) by (compute);
}

// "Every serious finding is rejected with a clause, or postponed with a reason and an allowed date: Yes".
proof fn golden_rejected_and_postponed_findings_are_disposed() {
    assert(spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![spec_standing_after(Standing::Open, FindingEvent::OwnerRejects), spec_standing_after(Standing::Open, FindingEvent::OwnerPostpones)] }, seq![1u8])) by (compute);
}

// "A finding was accepted, and no check of the fixes ran after that: No".
proof fn golden_accepted_finding_without_a_check_is_not_disposed() {
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![spec_standing_after(Standing::Open, FindingEvent::OwnerAccepts)] }, seq![1u8])) by (compute);
}

// "The check says that each accepted finding is fixed, and no serious fault of the fix is open: Yes".
proof fn golden_fixed_finding_is_disposed_and_open_fault_of_the_fix_is_not() {
    assert(spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid, SessionEnd::Valid], version: seq![1u8], findings: seq![spec_standing_after(Standing::Accepted, FindingEvent::CheckSaysFixed)] }, seq![1u8])) by (compute);
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid, SessionEnd::Valid], version: seq![1u8], findings: seq![spec_standing_after(Standing::Accepted, FindingEvent::CheckSaysFixed), Standing::Open] }, seq![1u8])) by (compute);
}

// "The check says "not fixed", and you postponed or rejected that finding after it: Yes". Before that it is open.
proof fn golden_finding_that_is_not_fixed_is_open_until_a_new_decision() {
    assert(spec_standing_after(Standing::Accepted, FindingEvent::CheckSaysNotFixed) == Standing::Open) by (compute);
    assert(spec_standing_after(spec_standing_after(Standing::Accepted, FindingEvent::CheckSaysNotFixed), FindingEvent::OwnerPostpones) == Standing::Postponed) by (compute);
    assert(spec_standing_after(spec_standing_after(Standing::Accepted, FindingEvent::CheckSaysNotFixed), FindingEvent::OwnerRejects) == Standing::Rejected) by (compute);
}

// "A review or a check is about another version, with a change that nobody checked: No".
proof fn golden_review_of_another_version_is_not_disposed() {
    assert(!spec_every_finding_disposed(Review::Read { sessions: seq![SessionEnd::Valid], version: seq![2u8], findings: seq![] }, seq![1u8])) by (compute);
}

// Part 3: "A "no" to the first [...] stops the task and asks you". A later check can look at the same fix again.
proof fn golden_fixed_finding_that_a_later_check_finds_again_is_open() {
    assert(spec_standing_after(Standing::Fixed, FindingEvent::CheckSaysNotFixed) == Standing::Open) by (compute);
}

// Part 2: "Until you merge, you can turn it into a task with a date".
proof fn golden_small_finding_can_be_postponed() {
    assert(spec_standing_after(Standing::Noted, FindingEvent::OwnerPostpones) == Standing::Postponed) by (compute);
}

// Part 3: the check gets only the accepted findings, so it settles no other one.
proof fn golden_check_does_not_settle_a_finding_without_a_decision() {
    assert(spec_standing_after(Standing::Open, FindingEvent::CheckSaysFixed) == Standing::Open) by (compute);
    assert(spec_standing_after(Standing::Postponed, FindingEvent::CheckSaysNotFixed) == Standing::Postponed) by (compute);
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

// Decision 0009: "A blank text counts as a missing text". The clause is empty.
proof fn golden_rejected_with_empty_clause_is_not_complete() {
    assert(!spec_disposition_complete(Disposition::Rejected { clause: seq![] }, 100, 30)) by (compute);
}

// Decision 0009: "A blank text counts as a missing text". The clause is blank.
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

// Decision 0009: "A blank text counts as a missing text". The reason is empty.
proof fn golden_deferred_with_empty_reason_is_not_complete() {
    assert(!spec_disposition_complete(Disposition::Deferred { reason: seq![], due_day: 101 }, 100, 30)) by (compute);
}

// Decision 0009: "A deferral is due today or later". The due date is today.
proof fn golden_deferred_until_today_is_complete() {
    assert(spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 100 },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "A deferral is due today or later". The due date is yesterday.
proof fn golden_deferred_until_yesterday_is_not_complete() {
    assert(!spec_disposition_complete(
        Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 99 },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "not after the limit in pdd.toml". The due date is at the limit.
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

// Decision 0009: "A blank text counts as a missing text". The clause is empty.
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

// Decision 0009: "A blank text counts as a missing text". The clause is blank.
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

// Decision 0009: "A blank text counts as a missing text". The reason is empty.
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

// Decision 0009: "A deferral is due today or later". The due date is today.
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

// Decision 0009: "A deferral is due today or later". The due date is yesterday.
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

// Decision 0009: "The text is needed only when the block has no findings". The block has none, and the text is empty.
proof fn golden_empty_text_does_not_answer_block_with_no_findings() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 3, text: seq![], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "The text is needed only when the block has no findings". The block has none, and the text is blank.
proof fn golden_blank_text_does_not_answer_block_with_no_findings() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer { phase: 3, text: seq![b' ', b'\n'], dispositions: seq![] },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "A block with no review findings needs only a text".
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

// Decision 0009: "Two decisions for one finding make the answer invalid". The two are equal.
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

// Proposal 0010, "What is proved": "complete". The incomplete disposition is the first of two.
proof fn golden_incomplete_first_disposition_of_two_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Rejected { clause: seq![] } },
                FindingDisposition { finding: 8, disposition: Disposition::Accepted },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "will be ignored". Finding 9 is not in the block.
proof fn golden_disposition_for_unknown_finding_is_ignored() {
    assert(spec_repair_valid(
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

// Decision 0009: "will be ignored". Finding 9 is not in the block, and its disposition is incomplete.
proof fn golden_incomplete_disposition_for_unknown_finding_is_ignored() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 9, disposition: Disposition::Rejected { clause: seq![] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "will be ignored". Finding 9 is not in the block, and it has two dispositions.
proof fn golden_two_dispositions_for_unknown_finding_are_ignored() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 9, disposition: Disposition::Accepted },
                FindingDisposition { finding: 7, disposition: Disposition::Accepted },
                FindingDisposition { finding: 9, disposition: Disposition::Accepted },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "will be ignored". The block has no findings, and the disposition is incomplete.
proof fn golden_disposition_in_answer_to_block_with_no_findings_is_ignored() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer {
            phase: 3,
            text: seq![b'o', b'k'],
            dispositions: seq![
                FindingDisposition { finding: 9, disposition: Disposition::Rejected { clause: seq![] } },
            ],
        },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "will be ignored". A disposition for finding 9 does not replace the text that a block with no
// findings needs.
proof fn golden_disposition_for_unknown_finding_does_not_replace_text() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![] },
        Answer {
            phase: 3,
            text: seq![],
            dispositions: seq![FindingDisposition { finding: 9, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "will be ignored". A disposition for finding 9 does not stand in for the one that finding 8 needs.
proof fn golden_disposition_for_unknown_finding_does_not_replace_missing_one() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 8] },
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

// Decision 0009: "One decision for a repeated number settles every finding with that number".
proof fn golden_one_disposition_for_repeated_finding_id_is_valid_repair() {
    assert(spec_repair_valid(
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

// Decision 0009: "Two decisions for one finding make the answer invalid", also for a repeated id.
proof fn golden_two_dispositions_for_repeated_finding_id_is_not_valid_repair() {
    assert(!spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7, 7] },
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

// Decision 0009: "The text is needed only when the block has no findings". The text is empty.
proof fn golden_empty_text_with_each_finding_decided_is_valid_repair() {
    assert(spec_repair_valid(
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

// Decision 0009: "The text is needed only when the block has no findings". The text is blank.
proof fn golden_blank_text_with_each_finding_decided_is_valid_repair() {
    assert(spec_repair_valid(
        OpenBlock { phase: 3, findings: seq![7] },
        Answer {
            phase: 3,
            text: seq![b' ', b'\n'],
            dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }],
        },
        100,
        30,
    )) by (compute);
}

// Decision 0009: "not after the limit in pdd.toml". The due date is at the limit.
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

// Decision 0009: "A path with .. or . or an empty part is never allowed". This is the part `.`.
proof fn golden_dot_part_is_not_name() {
    assert(!spec_part_is_name(seq![b'.'])) by (compute);
}

// Decision 0009: "A path with .. or . or an empty part is never allowed". This is the part `..`.
proof fn golden_dot_dot_part_is_not_name() {
    assert(!spec_part_is_name(seq![b'.', b'.'])) by (compute);
}

// Decision 0009: "A path with .. or . or an empty part is never allowed". This is an empty part.
proof fn golden_empty_part_is_not_name() {
    assert(!spec_part_is_name(seq![])) by (compute);
}

// Proposal 0010, "What is proved": a changed path. `a/b` is two parts that were not split.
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

// Proposal 0010, "What is proved": "below a directory". The entry `driver/a.rs` is a file, not a directory.
proof fn golden_path_below_listed_file_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's'], seq![b's', b'r', b'c']],
        seq![AllowedOutput::File(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']])],
    )) by (compute);
}

// Decision 0009: "not the directory path itself". A file or a link replaces the directory `driver/`.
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

// Decision 0009: "A path with .. or . or an empty part is never allowed".
// `driver/../src` leaves the directory.
proof fn golden_path_with_dot_dot_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'.', b'.'], seq![b's', b'r', b'c']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Decision 0009: "A path with .. or . or an empty part is never allowed".
// `driver/./a.rs` stays in the directory, and is not allowed.
proof fn golden_path_with_dot_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'.'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Decision 0009: "A path with .. or . or an empty part is never allowed".
// `driver//a.rs` has an empty part.
proof fn golden_path_with_empty_part_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Decision 0009: "A path with .. or . or an empty part is never allowed". The
// absolute path `/driver/a.rs` starts with an empty part. `outputs` lists the same absolute path.
proof fn golden_absolute_path_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![], seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::File(seq![seq![], seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']])],
    )) by (compute);
}

// The empty path as no parts, which the driver does not make, even when `outputs` lists it.
proof fn golden_path_with_no_parts_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![],
        seq![AllowedOutput::File(seq![])],
    )) by (compute);
}

// Decision 0009: "A path with .. or . or an empty part is never allowed".
// The empty path as one empty part, even when `outputs` lists it.
proof fn golden_path_of_one_empty_part_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![]],
        seq![AllowedOutput::File(seq![seq![]])],
    )) by (compute);
}

// A part that holds `/` means that the driver split the path wrongly: here `/a.rs` is one part.
proof fn golden_part_with_slash_is_not_allowed() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'/', b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Decision 0009: "No entry can allow the whole repository". The output `/` is a directory with one empty part.
proof fn golden_root_directory_allows_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![]])],
    )) by (compute);
}

// Decision 0009: "No entry can allow the whole repository". A directory with no parts allows nothing. The driver does
// not make this value.
proof fn golden_directory_with_no_parts_allows_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![])],
    )) by (compute);
}

// Decision 0009: "No entry can allow the whole repository". The output `./` allows nothing.
proof fn golden_dot_directory_allows_nothing() {
    assert(!spec_path_allowed(
        seq![seq![b'd', b'r', b'i', b'v', b'e', b'r'], seq![b'a', b'.', b'r', b's']],
        seq![AllowedOutput::Directory(seq![seq![b'.']])],
    )) by (compute);
}

} // verus!
