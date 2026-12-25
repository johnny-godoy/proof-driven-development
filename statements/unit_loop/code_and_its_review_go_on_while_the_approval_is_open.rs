// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0012-code-may-start-before-approval.md: "After the attack and the statement review, the driver marks the statements `provisional` and starts the code. It does not wait for the owner."
// pdd-claim: In the code stage the next work is the code and in the code review the review, with or without the approval; the page with the statements is open exactly while the approval is missing.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn code_and_its_review_go_on_while_the_approval_is_open(u: LoopUnit, out: Next) -> bool {
    match u.stage {
        Stage::Code => out == Next { work: Work::WriteCode, approval_open: !u.approved },
        Stage::CodeReview => out == Next { work: Work::ReviewCode, approval_open: !u.approved },
        _ => true,
    }
}

proof fn code_and_its_review_go_on_while_the_approval_is_open_holds(u: LoopUnit)
    ensures
        code_and_its_review_go_on_while_the_approval_is_open(u, spec_next_work(u)),
{
}

} // verus!
