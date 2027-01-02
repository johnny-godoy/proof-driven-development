// pdd-status: red
// pdd-sha256: none
// pdd-method-commit: 1b87eac00f24b30767cf62b6a758643e4283c448
// pdd-stale: false
// pdd-source: proposals/0026-one-review-then-a-check-of-the-fixes.md, the table "When a task is finished", all rows; and decisions/0009-review-answers-and-paths.md: "With no reviewer there are no findings, so the operation may become Done."
// pdd-claim: When no reviewer session could start, every finding counts as decided, because there is none. When sessions read the work, every finding counts as decided exactly when there was at least one session, each of them gave a valid result, they read the work as it is now, and no finding is open or waits for the check of its fix.
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// The last session and the last finding are looked at here, and the predicate asks the same about the ones before them.
pub open spec fn work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review: Review, work: Seq<u8>, out: bool) -> bool
    decreases
        (match review { Review::NoReviewer => 0, Review::Read { sessions, version, findings } => sessions.len() + findings.len() }),
        (if out { 0int } else { 1int }),
{
    match review {
        Review::NoReviewer => out,
        Review::Read { sessions, version, findings } => if !out {
            !work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review, work, true)
        } else if sessions.len() == 0 || version != work || !(sessions.last() is Valid) {
            false
        } else if findings.len() > 0 {
            &&& !(findings.last() is Open)
            &&& !(findings.last() is Accepted)
            &&& work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(Review::Read { sessions, version, findings: findings.drop_last() }, work, true)
        } else if sessions.len() > 1 {
            work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(Review::Read { sessions: sessions.drop_last(), version, findings }, work, true)
        } else {
            true
        },
    }
}

proof fn lemma_finished_exactly(review: Review, work: Seq<u8>)
    ensures
        work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review, work, true) == spec_every_finding_disposed(review, work),
    decreases match review { Review::NoReviewer => 0, Review::Read { sessions, version, findings } => sessions.len() + findings.len() },
{
    reveal_with_fuel(each_session_is_valid, 2);
    reveal_with_fuel(each_finding_is_settled, 2);
    if let Review::Read { sessions, version, findings } = review {
        if sessions.len() > 0 && findings.len() > 0 {
            lemma_finished_exactly(Review::Read { sessions, version, findings: findings.drop_last() }, work);
        } else if sessions.len() > 1 {
            lemma_finished_exactly(Review::Read { sessions: sessions.drop_last(), version, findings }, work);
        }
    }
}

proof fn work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits_holds(review: Review, work: Seq<u8>)
    ensures
        work_is_finished_exactly_with_no_reviewer_or_when_each_session_read_this_version_and_no_finding_waits(review, work, spec_every_finding_disposed(review, work)),
{
    lemma_finished_exactly(review, work);
}

} // verus!
