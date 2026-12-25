// pdd-status: frozen
// pdd-sha256: 9bf2df4e4b52041783d9c73c0cf3b6a0991b1abb4e867def4d2b46b4e0d78c06
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0013-next-step-of-a-unit.md: "An agent may send it back, but at most twice, and then it asks me."
// pdd-claim: An agent sends the unit back only for the text that it works on, only while it has a send-back left, and each time uses one: to the statements or the spec from the statement review and the code review, while the owner did not approve the text (reading: what the owner approved, an agent does not change) and an attack round is left (reading: else nobody would attack the new statements), and to the code from the code review and from the check of the whole branch, which runs only after the approval. The rounds do not start again (reading). Else nothing changes.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn agent_sends_back_at_most_twice_and_never_an_approved_text(limit: u32, u: LoopUnit, o: Outcome, out: LoopUnit) -> bool {
    match o {
        Outcome::ChangeStatements { text, by: Sender::Agent } => if u.send_backs_left > 0 && text == u.text && !u.approved && u.rounds_left > 0 && (u.stage is StatementReview || u.stage is CodeReview) {
            out.stage is Statements && out.text == u.text && out.approved == false && out.rounds_left == u.rounds_left && out.send_backs_left + 1 == u.send_backs_left
        } else {
            out == u
        },
        Outcome::ChangeSpec { text, by: Sender::Agent } => if u.send_backs_left > 0 && text == u.text && !u.approved && u.rounds_left > 0 && (u.stage is StatementReview || u.stage is CodeReview) {
            out.stage is Spec && out.text == u.text && out.approved == false && out.rounds_left == u.rounds_left && out.send_backs_left + 1 == u.send_backs_left
        } else {
            out == u
        },
        Outcome::RedoCode { text, by: Sender::Agent } => if u.send_backs_left > 0 && text == u.text && (u.stage is CodeReview || (u.stage is BranchCheck && u.approved)) {
            out.stage is Code && out.text == u.text && out.approved == u.approved && out.rounds_left == u.rounds_left && out.send_backs_left + 1 == u.send_backs_left
        } else {
            out == u
        },
        _ => true,
    }
}

proof fn agent_sends_back_at_most_twice_and_never_an_approved_text_holds(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        agent_sends_back_at_most_twice_and_never_an_approved_text(limit, u, o, spec_after(limit, u, o)),
{
}

} // verus!
