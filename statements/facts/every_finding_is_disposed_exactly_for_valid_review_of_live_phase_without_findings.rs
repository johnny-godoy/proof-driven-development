// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": ""Every finding has a disposition" is true exactly when the reviewer of the live phase gave a valid result with no findings"
// pdd-claim: The fact "Every finding has a disposition" is true exactly when the review ended with a valid result whose phase is the live phase and that has no findings; a valid result of any other phase does not count (depends on the open choice: with no reviewer session, the fact is false).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn every_finding_is_disposed_exactly_for_valid_review_of_live_phase_without_findings(end: ReviewEnd, live_phase: u32, out: bool) -> bool {
    match end {
        ReviewEnd::ValidResult { phase, findings } => out == (phase == live_phase && findings.len() == 0),
        _ => !out,
    }
}

proof fn every_finding_is_disposed_exactly_for_valid_review_of_live_phase_without_findings_holds(end: ReviewEnd, live_phase: u32)
    ensures
        every_finding_is_disposed_exactly_for_valid_review_of_live_phase_without_findings(end, live_phase, spec_every_finding_disposed(end, live_phase)),
{

}

} // verus!
