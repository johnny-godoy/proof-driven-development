// pdd-status: frozen
// pdd-sha256: 82a34ea08a80c8b8d9b2840857ab925a063615c1c53e8b0a31a6847889f2fc5a
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0014-full-loop-in-the-driver.md: "When you reject a statement, the unit goes back to step 3 with your reason, and the code that was built on it starts again."; decisions/0013-next-step-of-a-unit.md: "Yes. All rounds again.", "Yes. The statements and the approval stay." and "Yes. It goes through the loop again."
// pdd-claim: The owner can send the unit back, also a finished one, for the text that it works on: to the statements (while the spec is being written the unit stays there, because the statements follow anyway) and to the spec, from every stage, which takes back the approval and starts all rounds again; and to the code from the code step on, which keeps the statements, the approval and (reading) the rounds. Each time, an agent has two send-backs again (reading: the owner has just looked at the unit). Else nothing changes.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::ChangeStatements { text, by: Sender::Owner } => out == if text == u.text { LoopUnit { stage: if u.stage is Spec { Stage::Spec } else { Stage::Statements }, text: u.text, approved: false, rounds_left: limit, send_backs_left: 2 } } else { u },
        Outcome::ChangeSpec { text, by: Sender::Owner } => out == if text == u.text { LoopUnit { stage: Stage::Spec, text: u.text, approved: false, rounds_left: limit, send_backs_left: 2 } } else { u },
        Outcome::RedoCode { text, by: Sender::Owner } => out == if (u.stage is Code || u.stage is CodeReview || u.stage is BranchCheck || u.stage is Done) && text == u.text { LoopUnit { stage: Stage::Code, send_backs_left: 2, ..u } } else { u },
        _ => true,
    }
}

proof fn owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
