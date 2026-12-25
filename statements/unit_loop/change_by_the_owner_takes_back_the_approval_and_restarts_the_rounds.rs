// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "When you reject a statement, the unit goes back to step 3 with your reason, and the code that was built on it starts again."
// pdd-claim: When the owner changes the statements that the unit works on, the unit goes back to the statements from every stage but the spec, where nothing changes. Reading: the owner can also send the unit back to the spec, both work for a finished unit too, both take back the approval, and all allowed rounds start again. An answer about another text changes nothing.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn change_by_the_owner_takes_back_the_approval_and_restarts_the_rounds(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::ChangeStatements { text } => out == if !(u.stage is Spec) && text == u.text { LoopUnit { stage: Stage::Statements, text: u.text, approved: false, rounds_left: limit } } else { u },
        Outcome::ChangeSpec { text } => out == if text == u.text { LoopUnit { stage: Stage::Spec, text: u.text, approved: false, rounds_left: limit } } else { u },
        _ => true,
    }
}

proof fn change_by_the_owner_takes_back_the_approval_and_restarts_the_rounds_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        change_by_the_owner_takes_back_the_approval_and_restarts_the_rounds(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
