// The statements of the loop of a unit (unit 7) determine its spec, and the four rules of proposal 0014, section 2,
// hold for every sequence of outcomes, in any order, from a new unit. They rest on the duties T1 to T10 in spec.rs:
// what an outcome says is true, and so is its sender.
use vstd::prelude::*;
use crate::unit_loop::spec::*;
use crate::statements::*;

verus! {

/// Every statement of this unit together fixes the outputs of all three functions of its spec.
pub proof fn statements_determine_spec(limit: u32, first: LoopUnit, u: LoopUnit, next: Next, o: Outcome, out: LoopUnit)
    requires
        new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs(limit, first),
        code_goes_on_without_the_approval_and_the_last_check_waits_for_it(u, next),
        work_before_the_code_follows_the_stage_and_asks_only_without_rounds(u, next),
        agent_sends_back_at_most_twice_and_never_an_approved_text(limit, u, o, out),
        approval_counts_only_after_the_statement_review_and_for_the_same_text(limit, u, o, out),
        attack_round_leads_to_the_review_only_without_a_survivor(limit, u, o, out),
        more_rounds_come_only_from_the_owner_when_none_is_left(limit, u, o, out),
        new_statements_go_to_the_attack_without_an_approval(limit, u, o, out),
        owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again(limit, u, o, out),
        passed_step_leads_only_to_the_step_after_it(limit, u, o, out),
    ensures
        first == spec_new_unit(limit),
        next == spec_next_work(u),
        out == spec_after(limit, u, o),
{
}

// ---- The rules over a whole history ----

/// What the unit accepted so far, told apart from what it stores. Each number is the one that the outcome named, not
/// the one in the unit. An outcome that the unit ignored is not here.
pub struct History {
    /// The text of the last attack round, if it had no survivor and no change came after it.
    pub clean: Option<u64>,
    /// The text that the current code was proved against.
    pub proved: Option<u64>,
    /// The text that the owner approved, if nobody sent the statements or the spec back since.
    pub approved: Option<u64>,
    /// The text for which all gates passed on the whole branch, with the current code.
    pub checked: Option<u64>,
    /// How often an agent sent the unit back since the owner last did, or since the start.
    pub sent_back: int,
}

pub open spec fn no_history() -> History {
    History { clean: None, proved: None, approved: None, checked: None, sent_back: 0 }
}

/// The count after someone sent the unit back.
pub open spec fn count_after(h: History, by: Sender) -> int {
    if by is Agent { h.sent_back + 1 } else { 0 }
}

pub open spec fn history_after(limit: u32, u: LoopUnit, h: History, o: Outcome) -> History {
    if spec_after(limit, u, o) == u {
        h
    } else {
        match o {
            Outcome::RoundDone { text, survivors } => History { clean: if survivors { None } else { Some(text) }, ..h },
            Outcome::CodeDone { text } => History { proved: Some(text), ..h },
            Outcome::Approved { text } => History { approved: Some(text), ..h },
            Outcome::BranchChecked { text } => History { checked: Some(text), ..h },
            Outcome::RedoCode { by, .. } => {
                History { proved: None, checked: None, sent_back: count_after(h, by), ..h }
            },
            Outcome::NewText { .. } => History { sent_back: h.sent_back, ..no_history() },
            Outcome::ChangeStatements { by, .. } => History { sent_back: count_after(h, by), ..no_history() },
            Outcome::ChangeSpec { by, .. } => History { sent_back: count_after(h, by), ..no_history() },
            _ => h,
        }
    }
}

/// One outcome, with the number of rounds that the owner allowed at that time: `pdd.toml` can change during a unit.
pub struct Happened {
    pub outcome: Outcome,
    pub limit: u32,
}

/// The unit and its history after `hs`, from a new unit.
pub open spec fn run(limit: u32, hs: Seq<Happened>) -> (LoopUnit, History)
    decreases hs.len(),
{
    if hs.len() == 0 {
        (spec_new_unit(limit), no_history())
    } else {
        let (u, h) = run(limit, hs.drop_last());
        (spec_after(hs.last().limit, u, hs.last().outcome), history_after(hs.last().limit, u, h, hs.last().outcome))
    }
}

pub open spec fn attack_is_over(u: LoopUnit) -> bool {
    u.stage is StatementReview || u.stage is Code || u.stage is CodeReview || u.stage is BranchCheck || u.stage is Done
}

pub open spec fn history_fits(u: LoopUnit, h: History) -> bool {
    &&& attack_is_over(u) ==> h.clean == Some(u.text)
    &&& (u.stage is CodeReview || u.stage is BranchCheck || u.stage is Done) ==> h.proved == Some(u.text)
    &&& u.approved ==> h.approved == Some(u.text) && attack_is_over(u) && !(u.stage is StatementReview)
    &&& u.stage is Done ==> u.approved && h.checked == Some(u.text)
    // An answer of the owner that leaves the unit equal is not in the history; then the count is 0 already.
    &&& h.sent_back + u.send_backs_left == 2 && 0 <= h.sent_back
}

pub proof fn every_history_fits(limit: u32, hs: Seq<Happened>)
    ensures
        history_fits(run(limit, hs).0, run(limit, hs).1),
    decreases hs.len(),
{
    if hs.len() > 0 {
        every_history_fits(limit, hs.drop_last());
    }
}

/// R1: "No code is written before a whole attack round had no survivor." The round was on the text that the code is
/// written for, and no change came after it.
pub proof fn code_is_written_only_after_a_round_without_a_survivor(limit: u32, hs: Seq<Happened>)
    ensures
        spec_next_work(run(limit, hs).0).work is WriteCode ==> run(limit, hs).1.clean == Some(run(limit, hs).0.text),
{
    every_history_fits(limit, hs);
}

/// R2: "A unit is finished only when you approved every statement, and the approved text is the text that the code was
/// proved against." The last round on that text had no survivor, and the gates passed on the whole branch.
pub proof fn finished_unit_has_one_text_attacked_approved_proved_and_checked(limit: u32, hs: Seq<Happened>)
    ensures
        spec_next_work(run(limit, hs).0).work is Finished ==> {
            let h = run(limit, hs).1;
            h.approved is Some && h.approved == h.proved && h.approved == h.clean && h.approved == h.checked
        },
{
    every_history_fits(limit, hs);
}

/// R3: "A changed statement sends the unit back to the attack." Another text goes to the attack without an approval. A
/// change goes back to the statements or the spec, also without an approval, and from there only a new
/// text leads on, which goes to the attack.
pub proof fn changed_statement_goes_to_the_attack(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        ({
            let n = spec_after(limit, u, o);
            &&& n.text != u.text ==> n.stage is Attack && !n.approved && n.text > u.text
            &&& o is ChangeStatements && n != u ==> n.stage is Statements || (n.stage is Spec && u.stage is Spec)
            &&& o is ChangeSpec && n != u ==> n.stage is Spec
            &&& o == (Outcome::ChangeSpec { text: u.text, by: Sender::Owner }) ==> n.stage is Spec
            &&& o == (Outcome::ChangeStatements { text: u.text, by: Sender::Owner }) ==> {
                n.stage is Statements || (n.stage is Spec && u.stage is Spec)
            }
            &&& (o is ChangeStatements || o is ChangeSpec) && n != u ==> !n.approved
            &&& u.stage is Statements && n != u ==> {
                n.stage is Attack && n.text > u.text || n.stage is Statements || n.stage is Spec
            }
            &&& u.stage is Spec && n != u ==> n.stage is Statements || n.stage is Spec
        }),
{
}

pub open spec fn is_sent_back_by_the_owner(o: Outcome) -> bool {
    match o {
        Outcome::ChangeStatements { by, .. } => by is Owner,
        Outcome::ChangeSpec { by, .. } => by is Owner,
        Outcome::RedoCode { by, .. } => by is Owner,
        _ => false,
    }
}

pub open spec fn is_sent_back_by_an_agent(o: Outcome) -> bool {
    match o {
        Outcome::ChangeStatements { by, .. } => by is Agent,
        Outcome::ChangeSpec { by, .. } => by is Agent,
        Outcome::RedoCode { by, .. } => by is Agent,
        _ => false,
    }
}

/// The outcomes of the work of the unit, and an agent that sends it back. The others come from the owner alone (T4).
pub open spec fn is_from_work(o: Outcome) -> bool {
    o is SpecDone || o is NewText || o is RoundDone || o is StatementsReviewed || o is CodeDone || o is CodeReviewed
        || o is BranchChecked || is_sent_back_by_an_agent(o)
}

/// A number that every step without the owner makes smaller.
pub open spec fn steps_left(u: LoopUnit) -> int {
    9 * u.rounds_left + 9 * u.send_backs_left + match u.stage {
        Stage::Spec => 8int,
        Stage::Statements => 7,
        Stage::Kill => 6,
        Stage::Attack => 5,
        Stage::StatementReview => 4,
        Stage::Code => 3,
        Stage::CodeReview => 2,
        Stage::BranchCheck => 1,
        Stage::Done => 0,
    }
}

pub proof fn step_without_the_owner_leaves_fewer_steps(limit: u32, u: LoopUnit, o: Outcome)
    requires
        is_from_work(o),
        spec_after(limit, u, o) != u,
    ensures
        0 <= steps_left(spec_after(limit, u, o)) < steps_left(u),
{
}

/// Whether each of `hs`, one after the other from the unit `u`, comes from work and changes the unit.
pub open spec fn all_work_that_counts(u: LoopUnit, hs: Seq<Happened>) -> bool
    decreases hs.len(),
{
    hs.len() == 0 || (is_from_work(hs[0].outcome) && spec_after(hs[0].limit, u, hs[0].outcome) != u
        && all_work_that_counts(spec_after(hs[0].limit, u, hs[0].outcome), hs.drop_first()))
}

/// R4, first half: without an answer of the owner, a unit makes at most nine steps for each round left, nine for
/// each send-back that an agent has left, and eight more.
pub proof fn loop_without_the_owner_ends(u: LoopUnit, hs: Seq<Happened>)
    requires
        all_work_that_counts(u, hs),
    ensures
        hs.len() <= steps_left(u) <= 9 * u.rounds_left + 9 * u.send_backs_left + 8,
    decreases hs.len(),
{
    if hs.len() > 0 {
        step_without_the_owner_leaves_fewer_steps(hs[0].limit, u, hs[0].outcome);
        loop_without_the_owner_ends(spec_after(hs[0].limit, u, hs[0].outcome), hs.drop_first());
    }
}

/// D13: "An agent may send it back, but at most twice, and then it asks me." Over every history, an agent sent the unit
/// back at most twice since the owner last did.
pub proof fn agent_sends_back_at_most_twice(limit: u32, hs: Seq<Happened>)
    ensures
        0 <= run(limit, hs).1.sent_back <= 2,
        run(limit, hs).1.sent_back == 2 ==> spec_next_work(run(limit, hs).0).agent_may is AskOnly,
{
    every_history_fits(limit, hs);
}

/// One step of it. Each send-back of an agent that counts uses one, and only the owner, who sends the unit back, gives
/// two again. What the owner approved, an agent does not change: it sends back only the code.
pub proof fn send_back_of_an_agent_uses_one_and_keeps_what_is_approved(limit: u32, u: LoopUnit, o: Outcome)
    ensures
        ({
            let n = spec_after(limit, u, o);
            &&& n.send_backs_left > u.send_backs_left ==> n.send_backs_left == 2 && is_sent_back_by_the_owner(o)
            &&& is_sent_back_by_an_agent(o) && n != u ==> n.send_backs_left + 1 == u.send_backs_left
            &&& is_sent_back_by_an_agent(o) && u.approved ==> {
                n == u || (n.stage is Code && n.approved && n.text == u.text)
            }
        }),
{
}

/// `agent_may` tells the driver the truth: an agent sends the unit back exactly when it allows that,
/// for the current text. About another text nothing counts, which a statement says.
pub proof fn agent_may_says_what_counts(limit: u32, u: LoopUnit)
    ensures
        ({
            let may = spec_next_work(u).agent_may;
            let counts = |o: Outcome| spec_after(limit, u, o) != u;
            &&& may is SendBack <==> counts(Outcome::ChangeStatements { text: u.text, by: Sender::Agent })
            &&& may is SendBack <==> counts(Outcome::ChangeSpec { text: u.text, by: Sender::Agent })
            &&& (may is RedoCode || (may is SendBack && u.stage is CodeReview))
                <==> counts(Outcome::RedoCode { text: u.text, by: Sender::Agent })
        }),
{
}

/// The outcome that ends the work `w` on the text `text`.
pub open spec fn outcome_of(w: Work, text: u64, survivors: bool, new_text: u64) -> Option<Outcome> {
    match w {
        Work::WriteSpec => Some(Outcome::SpecDone),
        Work::WriteStatements | Work::KillSurvivors => Some(Outcome::NewText { text: new_text }),
        Work::AttackStatements => Some(Outcome::RoundDone { text, survivors }),
        Work::ReviewStatements => Some(Outcome::StatementsReviewed { text }),
        Work::WriteCode => Some(Outcome::CodeDone { text }),
        Work::ReviewCode => Some(Outcome::CodeReviewed { text }),
        Work::CheckBranch => Some(Outcome::BranchChecked { text }),
        Work::AskAfterLastRound | Work::WaitForApproval | Work::Finished => None,
    }
}

/// R4, second half: with at least one allowed round (T8) the loop never hangs. The end of the work that is named always
/// moves the unit. An agent that sends it back moves it too, when `agent_may` allows it (`agent_may_says_what_counts`).
/// Where no work is named, the unit is finished, or the answer of the owner leads to work.
pub proof fn loop_never_hangs(limit: u32, u: LoopUnit, survivors: bool, new_text: u64)
    requires
        limit > 0,
        new_text > u.text,
    ensures
        ({
            let w = spec_next_work(u).work;
            let work_after = |o: Outcome| spec_next_work(spec_after(limit, u, o)).work;
            match outcome_of(w, u.text, survivors, new_text) {
                Some(o) => is_from_work(o) && spec_after(limit, u, o) != u,
                None => {
                    ||| w is Finished
                    ||| w is WaitForApproval && work_after(Outcome::Approved { text: u.text }) is CheckBranch
                    ||| {
                        &&& w is AskAfterLastRound
                        &&& work_after(Outcome::MoreRounds { text: u.text }) is AttackStatements
                            || work_after(Outcome::MoreRounds { text: u.text }) is KillSurvivors
                        &&& work_after(Outcome::ChangeStatements { text: u.text, by: Sender::Owner }) is WriteStatements
                        &&& work_after(Outcome::ChangeSpec { text: u.text, by: Sender::Owner }) is WriteSpec
                    }
                },
            }
        }),
{
}

} // verus!
