// pdd-status: frozen
// pdd-sha256: 05696fbad80002141c0d6112e930ff72c99de6c64942d72f90cec1a3156085ef
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "No code is written before a whole attack round had no survivor."; "The loop ends when a whole round has no survivor."
// pdd-claim: A round on the text of the unit uses up one of the rounds left and leads to the statement review when it had no survivor and to the kill when it had one; at any other stage, on another text or without rounds left it changes nothing.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn attack_round_leads_to_the_review_only_without_a_survivor(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::RoundDone { text, survivors } => if u.stage is Attack && u.rounds_left > 0 && text == u.text {
            out.text == u.text && out.approved == u.approved && out.rounds_left + 1 == u.rounds_left && out.send_backs_left == u.send_backs_left
                && (if survivors { out.stage is Kill } else { out.stage is StatementReview })
        } else {
            out == u
        },
        _ => true,
    }
}

proof fn attack_round_leads_to_the_review_only_without_a_survivor_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        attack_round_leads_to_the_review_only_without_a_survivor(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
