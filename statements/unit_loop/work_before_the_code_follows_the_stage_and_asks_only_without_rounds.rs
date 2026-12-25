// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md, table "The steps of a unit", steps 2 to 6, and "The driver stops and asks you after five rounds, because a unit that still has survivors then is probably too big."
// pdd-claim: Before the code, the next work is that of the stage and the page with the statements is closed; only in the attack and in the kill without rounds left, it is a question for the owner (reading: the driver asks before it kills the survivors of the last round).
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn work_before_the_code_follows_the_stage_and_asks_only_without_rounds(u: LoopUnit, out: Next) -> bool {
    match u.stage {
        Stage::Spec => out == Next { work: Work::WriteSpec, approval_open: false },
        Stage::Statements => out == Next { work: Work::WriteStatements, approval_open: false },
        Stage::Attack => out == Next { work: if u.rounds_left == 0 { Work::AskAfterLastRound } else { Work::AttackStatements }, approval_open: false },
        Stage::Kill => out == Next { work: if u.rounds_left == 0 { Work::AskAfterLastRound } else { Work::KillSurvivors }, approval_open: false },
        Stage::StatementReview => out == Next { work: Work::ReviewStatements, approval_open: false },
        _ => true,
    }
}

proof fn work_before_the_code_follows_the_stage_and_asks_only_without_rounds_holds(u: LoopUnit)
    ensures
        work_before_the_code_follows_the_stage_and_asks_only_without_rounds(u, spec_next_work(u)),
{
}

} // verus!
