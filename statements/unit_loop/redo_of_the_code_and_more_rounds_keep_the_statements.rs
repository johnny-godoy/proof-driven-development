// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "The driver stops and asks you after five rounds"; decisions/0011-full-loop.md: "Five rounds, then ask."
// pdd-claim: When no round is left, the owner can let the attack or the kill go on. Reading: all allowed rounds start again, and the owner can also send only the code back, from the code review on. Both are about the text that the unit works on and keep it and the approval; else they change nothing.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn redo_of_the_code_and_more_rounds_keep_the_statements(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::RedoCode { text } => out == if (u.stage is CodeReview || u.stage is BranchCheck || u.stage is Done) && text == u.text { LoopUnit { stage: Stage::Code, ..u } } else { u },
        Outcome::MoreRounds { text } => out == if (u.stage is Attack || u.stage is Kill) && u.rounds_left == 0 && text == u.text { LoopUnit { rounds_left: limit, ..u } } else { u },
        _ => true,
    }
}

proof fn redo_of_the_code_and_more_rounds_keep_the_statements_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        redo_of_the_code_and_more_rounds_keep_the_statements(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
