use vstd::prelude::*;
use crate::unit_loop::spec::*;
use crate::statements::*;

verus! {

/// A unit that enters the loop, when `limit` attack rounds are allowed.
pub fn new_unit(limit: u32) -> (r: LoopUnit)
    ensures
        new_unit_starts_at_the_spec_with_all_rounds_and_no_approval(limit, r),
{
    LoopUnit { stage: Stage::Spec, text: 0, approved: false, rounds_left: limit }
}

/// What comes next for a unit.
pub fn next_work(u: &LoopUnit) -> (r: Next)
    ensures
        code_and_its_review_go_on_while_the_approval_is_open(*u, r),
        last_check_of_the_branch_waits_for_the_approval(*u, r),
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
    Next { work, approval_open }
}

/// The text that an outcome is about. A finished spec has none yet.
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
            Outcome::ChangeStatements { text } => Some(text),
            Outcome::ChangeSpec { text } => Some(text),
            Outcome::RedoCode { text } => Some(text),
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
        Outcome::ChangeStatements { text } => Some(text),
        Outcome::ChangeSpec { text } => Some(text),
        Outcome::RedoCode { text } => Some(text),
        Outcome::MoreRounds { text } => Some(text),
    }
}

/// The unit after an outcome. An outcome that does not fit the stage, or that is about another text, changes nothing.
pub fn after(limit: u32, u: LoopUnit, o: Outcome) -> (r: LoopUnit)
    ensures
        approval_counts_only_after_the_statement_review_and_for_the_same_text(limit, u, o, r),
        attack_round_leads_to_the_review_only_without_a_survivor(limit, u, o, r),
        change_by_the_owner_takes_back_the_approval_and_restarts_the_rounds(limit, u, o, r),
        new_statements_go_to_the_attack_without_an_approval(limit, u, o, r),
        passed_step_leads_only_to_the_step_after_it(limit, u, o, r),
        redo_of_the_code_and_more_rounds_keep_the_statements(limit, u, o, r),
{
    if let Outcome::NewText { text } = o {
        let wanted = match u.stage {
            Stage::Statements => true,
            Stage::Kill => u.rounds_left > 0,
            _ => false,
        };
        if wanted && text > u.text {
            return LoopUnit { stage: Stage::Attack, text, approved: false, rounds_left: u.rounds_left };
        }
        return u;
    }
    if let Some(text) = text_of(&o) {
        if text != u.text {
            return u;
        }
    }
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
        (Outcome::ChangeStatements { .. }, Stage::Spec) => u,
        (Outcome::ChangeStatements { .. }, _) => {
            LoopUnit { stage: Stage::Statements, approved: false, rounds_left: limit, ..u }
        },
        (Outcome::ChangeSpec { .. }, _) => {
            LoopUnit { stage: Stage::Spec, approved: false, rounds_left: limit, ..u }
        },
        (Outcome::RedoCode { .. }, Stage::CodeReview | Stage::BranchCheck | Stage::Done) => {
            LoopUnit { stage: Stage::Code, ..u }
        },
        (Outcome::MoreRounds { .. }, Stage::Attack | Stage::Kill) => {
            LoopUnit { rounds_left: if u.rounds_left == 0 { limit } else { u.rounds_left }, ..u }
        },
        _ => u,
    }
}

} // verus!
