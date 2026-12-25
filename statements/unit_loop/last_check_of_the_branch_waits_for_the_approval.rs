// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md, table "The steps of a unit", step 9: "All gates pass on the whole branch, and the approved statements are in your branch. Then you merge the code"
// pdd-claim: After the code review, the next work is the check of the whole branch when the statements are approved, and else the unit waits for the approval with the page open; after that check the unit is finished.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn last_check_of_the_branch_waits_for_the_approval(u: LoopUnit, out: Next) -> bool {
    match u.stage {
        Stage::BranchCheck => out == if u.approved { Next { work: Work::CheckBranch, approval_open: false } } else { Next { work: Work::WaitForApproval, approval_open: true } },
        Stage::Done => out == Next { work: Work::Finished, approval_open: false },
        _ => true,
    }
}

proof fn last_check_of_the_branch_waits_for_the_approval_holds(u: LoopUnit)
    ensures
        last_check_of_the_branch_waits_for_the_approval(u, spec_next_work(u)),
{
}

} // verus!
