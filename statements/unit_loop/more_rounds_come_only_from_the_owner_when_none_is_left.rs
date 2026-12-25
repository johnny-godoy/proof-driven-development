// pdd-status: frozen
// pdd-sha256: 9154cea8104a13fdfdcb91654509612e9de4c74993065aedd680bd71a66ffaf8
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "The driver stops and asks you after five rounds"; decisions/0013-next-step-of-a-unit.md: "Yes. All rounds again."
// pdd-claim: When no round is left in the attack or in the kill, the owner can let the unit go on with the same text, and then all allowed rounds start again; nothing else changes, also not the send-backs of an agent (reading), and at any other time or for another text nothing changes at all.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn more_rounds_come_only_from_the_owner_when_none_is_left(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::MoreRounds { text } => out == if (u.stage is Attack || u.stage is Kill) && u.rounds_left == 0 && text == u.text { LoopUnit { rounds_left: limit, ..u } } else { u },
        _ => true,
    }
}

proof fn more_rounds_come_only_from_the_owner_when_none_is_left_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        more_rounds_come_only_from_the_owner_when_none_is_left(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
