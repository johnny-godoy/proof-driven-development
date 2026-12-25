// pdd-status: frozen
// pdd-sha256: 9ad669fee4d80b83d2ea6b55f1f0ebed26134a361ecc191338db82a9a45c9aed
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "the approved text is the text that the code was proved against"; decisions/0012-code-may-start-before-approval.md: "The start is all that changes."
// pdd-claim: The approval of the owner counts in the code stage, in the code review and before the check of the branch, only for the text that the unit works on, and it changes nothing else; else it changes nothing (reading: also during the statement review, when the page is not open yet).
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn approval_counts_only_after_the_statement_review_and_for_the_same_text(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::Approved { text } => out == if (u.stage is Code || u.stage is CodeReview || u.stage is BranchCheck) && text == u.text { LoopUnit { approved: true, ..u } } else { u },
        _ => true,
    }
}

proof fn approval_counts_only_after_the_statement_review_and_for_the_same_text_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        approval_counts_only_after_the_statement_review_and_for_the_same_text(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
