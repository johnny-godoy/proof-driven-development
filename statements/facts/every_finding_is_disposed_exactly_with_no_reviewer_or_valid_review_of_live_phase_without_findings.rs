// pdd-status: reopened
// pdd-sha256: e8eecb1df42cf49255fe2c3d625b9f9f2fe182423b190825d0b3319699d67b9a
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: true
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Every finding has a disposition" is true exactly when the reviewer of the live phase gave a valid result with no findings"; and decisions/0009-review-answers-and-paths.md: "With no reviewer there are no findings, so the operation may become Done."
// pdd-claim: The fact "Every finding has a disposition" is true exactly when no reviewer session started, or when the review ended with a valid result whose phase is the live phase and that has no findings (decision 0009: with no reviewer there are no findings, so the operation may become Done).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn every_finding_is_disposed_exactly_with_no_reviewer_or_valid_review_of_live_phase_without_findings(end: ReviewEnd, live_phase: u32, out: bool) -> bool {
    match end {
        ReviewEnd::ValidResult { phase, findings } => out == (phase == live_phase && findings.len() == 0),
        ReviewEnd::NoReviewer => out,
        ReviewEnd::TimedOut | ReviewEnd::NoValidResult => !out,
    }
}

proof fn every_finding_is_disposed_exactly_with_no_reviewer_or_valid_review_of_live_phase_without_findings_holds(end: ReviewEnd, live_phase: u32)
    ensures
        every_finding_is_disposed_exactly_with_no_reviewer_or_valid_review_of_live_phase_without_findings(end, live_phase, spec_every_finding_disposed(end, live_phase)),
{

}

} // verus!
