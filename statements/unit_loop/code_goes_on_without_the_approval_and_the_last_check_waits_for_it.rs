// pdd-status: frozen
// pdd-sha256: 5f5b36396c2168d4466ebc382cb80ebd22568247e4bdfbb09811f684296c1231
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0012-code-may-start-before-approval.md: "It does not wait for the owner."; proposals/0014-full-loop-in-the-driver.md, table "The steps of a unit", step 9: "All gates pass on the whole branch, and the approved statements are in your branch. Then you merge the code"; decisions/0013-next-step-of-a-unit.md: "An agent may send it back, but at most twice, and then it asks me."
// pdd-claim: From the code step on, the page with the statements is open exactly while the approval is missing; the code and its review go on without the approval, the check of the whole branch waits for it, and after that check the unit is finished. While an agent has a send-back left, it may send back everything from the code review, but once the statements are approved or no attack round is left (readings), only the code, from the code review and from the last check.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn code_goes_on_without_the_approval_and_the_last_check_waits_for_it(u: LoopUnit, out: Next) -> bool {
    match u.stage {
        Stage::Code => out == Next { work: Work::WriteCode, approval_open: !u.approved, agent_may: AgentMay::AskOnly },
        Stage::CodeReview => out == Next {
            work: Work::ReviewCode,
            approval_open: !u.approved,
            agent_may: if u.send_backs_left == 0 { AgentMay::AskOnly } else if u.approved || u.rounds_left == 0 { AgentMay::RedoCode } else { AgentMay::SendBack },
        },
        Stage::BranchCheck => if u.approved {
            out == Next { work: Work::CheckBranch, approval_open: false, agent_may: if u.send_backs_left == 0 { AgentMay::AskOnly } else { AgentMay::RedoCode } }
        } else {
            out == Next { work: Work::WaitForApproval, approval_open: true, agent_may: AgentMay::AskOnly }
        },
        Stage::Done => out == Next { work: Work::Finished, approval_open: false, agent_may: AgentMay::AskOnly },
        _ => true,
    }
}

proof fn code_goes_on_without_the_approval_and_the_last_check_waits_for_it_holds(u: LoopUnit)
    ensures
        code_goes_on_without_the_approval_and_the_last_check_waits_for_it(u, spec_next_work(u)),
{
}

} // verus!
