// pdd-status: frozen
// pdd-sha256: 1b1bc09d1b4ba0ad48391c530bb6804820a6c914162e815146ccbc1f3cabfdab
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md, table "The steps of a unit", steps 2 and 6 to 9, and "A unit is finished only when you approved every statement, and the approved text is the text that the code was proved against."
// pdd-claim: A passed spec, statement review, code, code review or check of the branch moves the unit from exactly that stage to the next one, for the text of the unit, and changes nothing else; the check of the branch does so only with the approval; else the outcome changes nothing.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn passed_step_leads_only_to_the_step_after_it(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::SpecDone => out == if u.stage is Spec { LoopUnit { stage: Stage::Statements, ..u } } else { u },
        Outcome::StatementsReviewed { text } => out == if u.stage is StatementReview && text == u.text { LoopUnit { stage: Stage::Code, ..u } } else { u },
        Outcome::CodeDone { text } => out == if u.stage is Code && text == u.text { LoopUnit { stage: Stage::CodeReview, ..u } } else { u },
        Outcome::CodeReviewed { text } => out == if u.stage is CodeReview && text == u.text { LoopUnit { stage: Stage::BranchCheck, ..u } } else { u },
        Outcome::BranchChecked { text } => out == if u.stage is BranchCheck && u.approved && text == u.text { LoopUnit { stage: Stage::Done, ..u } } else { u },
        _ => true,
    }
}

proof fn passed_step_leads_only_to_the_step_after_it_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        passed_step_leads_only_to_the_step_after_it(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
