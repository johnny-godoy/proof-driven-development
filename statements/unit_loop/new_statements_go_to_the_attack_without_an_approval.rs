// pdd-status: frozen
// pdd-sha256: 9a39c5b7ee11baef2a24dc1804b4ae9598f42deec78f9f03999af4f14bec8b03
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "A changed statement sends the unit back to the attack."; "After a kill, a new red team attacks again, in a new session."
// pdd-claim: New statements, from the statement writer or from a kill with rounds left, go to the attack without an approval and with the same rounds and send-backs left, when their number is larger than the one before (reading: a number is never used twice); else they change nothing.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn new_statements_go_to_the_attack_without_an_approval(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::NewText { text } => out == if text > u.text && (u.stage is Statements || (u.stage is Kill && u.rounds_left > 0)) {
            LoopUnit { stage: Stage::Attack, text: text, approved: false, rounds_left: u.rounds_left, send_backs_left: u.send_backs_left }
        } else {
            u
        },
        _ => true,
    }
}

proof fn new_statements_go_to_the_attack_without_an_approval_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        new_statements_go_to_the_attack_without_an_approval(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
