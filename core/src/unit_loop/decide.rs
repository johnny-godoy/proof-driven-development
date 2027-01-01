use vstd::prelude::*;
use crate::unit_loop::spec::*;
use crate::statements::*;

verus! {

/// A unit that enters the loop, when `limit` attack rounds are allowed.
pub fn new_unit(limit: u32) -> (r: LoopUnit)
    ensures
        new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs(limit, r),
{
    LoopUnit { stage: Stage::Spec, text: 0, approved: false, rounds_left: limit, send_backs_left: 2 }
}

/// What comes next for a unit.
pub fn next_work(u: &LoopUnit) -> (r: Next)
    ensures
        code_goes_on_without_the_approval_and_the_last_check_waits_for_it(*u, r),
        work_before_the_code_follows_the_stage_and_asks_only_without_rounds(*u, r),
{
    let (work, approval_open) = match u.stage {
        Stage::Spec => (Work::WriteSpec, false),
        Stage::Statements => (Work::WriteStatements, false),
        Stage::Attack => (if u.rounds_left > 0 { Work::AttackStatements } else { Work::AskAfterLastRound }, false),
        Stage::Kill => (if u.rounds_left > 0 { Work::KillSurvivors } else { Work::AskAfterLastRound }, false),
        Stage::StatementReview => (Work::ReviewStatements, false),
        Stage::Code => (Work::WriteCode, !u.approved),
        Stage::CodeReview => (Work::ReviewCode, !u.approved),
        Stage::BranchCheck => (if u.approved { Work::CheckBranch } else { Work::WaitForApproval }, !u.approved),
        Stage::Done => (Work::Finished, false),
    };
    let agent_may = match u.stage {
        _ if u.send_backs_left == 0 => AgentMay::AskOnly,
        Stage::StatementReview if !u.approved && u.rounds_left > 0 => AgentMay::SendBack,
        Stage::CodeReview => if u.approved || u.rounds_left == 0 { AgentMay::RedoCode } else { AgentMay::SendBack },
        Stage::BranchCheck if u.approved => AgentMay::RedoCode,
        _ => AgentMay::AskOnly,
    };
    Next { work, approval_open, agent_may }
}

/// The text that an outcome is about. `SpecDone` names none.
fn text_of(o: &Outcome) -> (r: Option<u64>)
    ensures
        r == match *o {
            Outcome::SpecDone => None::<u64>,
            Outcome::NewText { text } => Some(text),
            Outcome::RoundDone { text, .. } => Some(text),
            Outcome::StatementsReviewed { text } => Some(text),
            Outcome::CodeDone { text } => Some(text),
            Outcome::CodeReviewed { text } => Some(text),
            Outcome::BranchChecked { text } => Some(text),
            Outcome::Approved { text } => Some(text),
            Outcome::ChangeStatements { text, .. } => Some(text),
            Outcome::ChangeSpec { text, .. } => Some(text),
            Outcome::RedoCode { text, .. } => Some(text),
            Outcome::MoreRounds { text } => Some(text),
        },
{
    match *o {
        Outcome::SpecDone => None,
        Outcome::NewText { text } => Some(text),
        Outcome::RoundDone { text, .. } => Some(text),
        Outcome::StatementsReviewed { text } => Some(text),
        Outcome::CodeDone { text } => Some(text),
        Outcome::CodeReviewed { text } => Some(text),
        Outcome::BranchChecked { text } => Some(text),
        Outcome::Approved { text } => Some(text),
        Outcome::ChangeStatements { text, .. } => Some(text),
        Outcome::ChangeSpec { text, .. } => Some(text),
        Outcome::RedoCode { text, .. } => Some(text),
        Outcome::MoreRounds { text } => Some(text),
    }
}

/// The unit after someone sent it back to `stage`. The caller decides whether that is allowed.
fn sent_back(limit: u32, u: LoopUnit, stage: Stage, by: Sender) -> (r: LoopUnit)
    requires
        by is Agent ==> u.send_backs_left > 0,
    ensures
        r.stage == stage,
        r.text == u.text,
        r.approved == (u.approved && stage is Code),
        r.rounds_left == if by is Owner && !(stage is Code) { limit } else { u.rounds_left },
        r.send_backs_left == if by is Owner { 2 } else { (u.send_backs_left - 1) as u32 },
{
    let only_code = matches!(stage, Stage::Code);
    let by_owner = matches!(by, Sender::Owner);
    LoopUnit {
        stage,
        text: u.text,
        approved: u.approved && only_code,
        rounds_left: if by_owner && !only_code { limit } else { u.rounds_left },
        send_backs_left: if by_owner { 2 } else { u.send_backs_left - 1 },
    }
}

/// The unit after an outcome. An outcome that does not fit the stage, or that is about another text, changes nothing.
pub fn after(limit: u32, u: LoopUnit, o: Outcome) -> (r: LoopUnit)
    ensures
        agent_sends_back_at_most_twice_and_never_an_approved_text(limit, u, o, r),
        approval_counts_only_after_the_statement_review_and_for_the_same_text(limit, u, o, r),
        attack_round_leads_to_the_review_only_without_a_survivor(limit, u, o, r),
        more_rounds_come_only_from_the_owner_when_none_is_left(limit, u, o, r),
        new_statements_go_to_the_attack_without_an_approval(limit, u, o, r),
        owner_sends_back_from_every_stage_and_gives_rounds_and_send_backs_again(limit, u, o, r),
        passed_step_leads_only_to_the_step_after_it(limit, u, o, r),
{
    if let Outcome::NewText { text } = o {
        let wanted = match u.stage {
            Stage::Statements => true,
            Stage::Kill => u.rounds_left > 0,
            _ => false,
        };
        if wanted && text > u.text {
            return LoopUnit { stage: Stage::Attack, text, approved: false, ..u };
        }
        return u;
    }
    if let Some(text) = text_of(&o) {
        if text != u.text {
            return u;
        }
    }
    let agent_may = next_work(&u).agent_may;
    match (o, &u.stage) {
        (Outcome::SpecDone, Stage::Spec) => LoopUnit { stage: Stage::Statements, ..u },
        (Outcome::RoundDone { survivors, .. }, Stage::Attack) if u.rounds_left > 0 => {
            let stage = if survivors { Stage::Kill } else { Stage::StatementReview };
            LoopUnit { stage, rounds_left: u.rounds_left - 1, ..u }
        },
        (Outcome::StatementsReviewed { .. }, Stage::StatementReview) => LoopUnit { stage: Stage::Code, ..u },
        (Outcome::CodeDone { .. }, Stage::Code) => LoopUnit { stage: Stage::CodeReview, ..u },
        (Outcome::CodeReviewed { .. }, Stage::CodeReview) => LoopUnit { stage: Stage::BranchCheck, ..u },
        (Outcome::BranchChecked { .. }, Stage::BranchCheck) if u.approved => LoopUnit { stage: Stage::Done, ..u },
        (Outcome::Approved { .. }, Stage::Code | Stage::CodeReview | Stage::BranchCheck) => {
            LoopUnit { approved: true, ..u }
        },
        (Outcome::ChangeStatements { by, .. }, stage) => {
            // While the spec is written, new statements follow anyway.
            let back_to = if matches!(stage, Stage::Spec) { Stage::Spec } else { Stage::Statements };
            let allowed = matches!(by, Sender::Owner) || matches!(agent_may, AgentMay::SendBack);
            if allowed { sent_back(limit, u, back_to, by) } else { u }
        },
        (Outcome::ChangeSpec { by, .. }, _) => {
            let allowed = matches!(by, Sender::Owner) || matches!(agent_may, AgentMay::SendBack);
            if allowed { sent_back(limit, u, Stage::Spec, by) } else { u }
        },
        (Outcome::RedoCode { by, .. }, Stage::Code | Stage::CodeReview | Stage::BranchCheck | Stage::Done) => {
            let allowed = matches!(by, Sender::Owner) || !matches!(agent_may, AgentMay::AskOnly);
            if allowed { sent_back(limit, u, Stage::Code, by) } else { u }
        },
        (Outcome::MoreRounds { .. }, Stage::Attack | Stage::Kill) => {
            LoopUnit { rounds_left: if u.rounds_left == 0 { limit } else { u.rounds_left }, ..u }
        },
        _ => u,
    }
}

} // verus!
