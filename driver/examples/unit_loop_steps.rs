//! Every step that a unit can take, as JSON, from the verified functions of `unit_loop`.
//!
//! `evidence/render_unit_loop.py` makes a page of it. The page looks each step up in this table and holds no rule of its
//! own, so what a person sees there is what the compiled code does.
//!
//! A unit keeps growing text numbers, so the table names a text only as "new", "current" or "old".

use pdd_core::unit_loop::decide::{after, new_unit, next_work};
use pdd_core::unit_loop::spec::*;

const LIMIT: u32 = 5;
const TEXT: u64 = 7;

type Key = (usize, bool, u32, u32);

fn stage(n: usize) -> Stage {
    match n {
        0 => Stage::Spec,
        1 => Stage::Statements,
        2 => Stage::Attack,
        3 => Stage::Kill,
        4 => Stage::StatementReview,
        5 => Stage::Code,
        6 => Stage::CodeReview,
        7 => Stage::BranchCheck,
        _ => Stage::Done,
    }
}

fn key(u: &LoopUnit) -> Key {
    let n = match u.stage {
        Stage::Spec => 0,
        Stage::Statements => 1,
        Stage::Attack => 2,
        Stage::Kill => 3,
        Stage::StatementReview => 4,
        Stage::Code => 5,
        Stage::CodeReview => 6,
        Stage::BranchCheck => 7,
        Stage::Done => 8,
    };
    (n, u.approved, u.rounds_left, u.send_backs_left)
}

fn outcomes() -> Vec<(&'static str, Outcome)> {
    use Sender::{Agent, Owner};
    let text = TEXT;
    vec![
        ("spec-done", Outcome::SpecDone),
        ("new-text", Outcome::NewText { text: TEXT + 1 }),
        ("round-clean", Outcome::RoundDone { text, survivors: false }),
        ("round-gap", Outcome::RoundDone { text, survivors: true }),
        ("statements-reviewed", Outcome::StatementsReviewed { text }),
        ("code-done", Outcome::CodeDone { text }),
        ("code-reviewed", Outcome::CodeReviewed { text }),
        ("branch-checked", Outcome::BranchChecked { text }),
        ("agent-statements", Outcome::ChangeStatements { text, by: Agent }),
        ("agent-spec", Outcome::ChangeSpec { text, by: Agent }),
        ("agent-code", Outcome::RedoCode { text, by: Agent }),
        ("you-approve", Outcome::Approved { text }),
        ("you-approve-old", Outcome::Approved { text: TEXT - 1 }),
        ("you-statements", Outcome::ChangeStatements { text, by: Owner }),
        ("you-spec", Outcome::ChangeSpec { text, by: Owner }),
        ("you-code", Outcome::RedoCode { text, by: Owner }),
        ("you-rounds", Outcome::MoreRounds { text }),
    ]
}

fn work(w: &Work) -> &'static str {
    match w {
        Work::WriteSpec => "WriteSpec",
        Work::WriteStatements => "WriteStatements",
        Work::AttackStatements => "AttackStatements",
        Work::KillSurvivors => "KillSurvivors",
        Work::ReviewStatements => "ReviewStatements",
        Work::WriteCode => "WriteCode",
        Work::ReviewCode => "ReviewCode",
        Work::CheckBranch => "CheckBranch",
        Work::AskAfterLastRound => "AskAfterLastRound",
        Work::WaitForApproval => "WaitForApproval",
        Work::Finished => "Finished",
    }
}

fn may(m: &AgentMay) -> &'static str {
    match m {
        AgentMay::AskOnly => "AskOnly",
        AgentMay::RedoCode => "RedoCode",
        AgentMay::SendBack => "SendBack",
    }
}

fn main() {
    let start = key(&new_unit(LIMIT));
    let mut units = vec![start];
    let mut rows = Vec::new();
    let mut at = 0;
    while at < units.len() {
        let (n, approved, rounds_left, send_backs_left) = units[at];
        let unit = || LoopUnit { stage: stage(n), text: TEXT, approved, rounds_left, send_backs_left };
        let next = next_work(&unit());
        let mut steps = Vec::new();
        for (name, outcome) in outcomes() {
            let result = after(LIMIT, unit(), outcome);
            let k = key(&result);
            // An outcome that changes nothing is not in the table.
            if k != units[at] || result.text != TEXT {
                let to = units.iter().position(|u| *u == k).unwrap_or_else(|| {
                    units.push(k);
                    units.len() - 1
                });
                steps.push(format!("\"{name}\":{to}"));
            }
        }
        rows.push(format!(
            "{{\"stage\":{n},\"approved\":{approved},\"rounds\":{rounds_left},\"sendBacks\":{send_backs_left},\
             \"work\":\"{}\",\"page\":{},\"agent\":\"{}\",\"steps\":{{{}}}}}",
            work(&next.work),
            next.approval_open,
            may(&next.agent_may),
            steps.join(",")
        ));
        at += 1;
    }
    println!("{{\"limit\":{LIMIT},\"units\":[\n{}\n]}}", rows.join(",\n"));
}
