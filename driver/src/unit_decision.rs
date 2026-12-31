//! What the owner decides about a whole unit: `pdd decide` (proposal 0014, "The steps of a unit"; decision 0013).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The command only leaves the decision in `plan/answers/`. The run
//! that goes on takes it, or else the next one. The core says what it changes (`pdd_core::unit_loop::decide::after`, PROVEN
//! ON CODE). The command first says in plain words why a decision would not count, so that none gets lost in silence (duty
//! T5 of the unit `unit_loop`).

use crate::operation::LEFT_ANSWERS;
use crate::unit_state::{unit_states, LoopState};
use pdd_core::unit_loop::spec::{Outcome, Sender};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// What the owner can decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Wish {
    /// Every statement of the text is right.
    Approve,
    /// All attack rounds again, after the last one.
    MoreRounds,
    ChangeStatements,
    ChangeSpec,
    /// Only the code again. The statements and their approval stay.
    RedoCode,
}

impl Wish {
    pub const ALL: [Wish; 5] =
        [Wish::Approve, Wish::MoreRounds, Wish::ChangeStatements, Wish::ChangeSpec, Wish::RedoCode];

    pub fn name(self) -> &'static str {
        match self {
            Wish::Approve => "approve",
            Wish::MoreRounds => "more-rounds",
            Wish::ChangeStatements => "change-statements",
            Wish::ChangeSpec => "change-spec",
            Wish::RedoCode => "redo-code",
        }
    }

    /// Whether the next session needs the owner's reason.
    pub fn needs_why(self) -> bool {
        matches!(self, Wish::ChangeStatements | Wish::ChangeSpec | Wish::RedoCode)
    }

    pub(crate) fn outcome(self, text: u64) -> Outcome {
        let by = Sender::Owner;
        match self {
            Wish::Approve => Outcome::Approved { text },
            Wish::MoreRounds => Outcome::MoreRounds { text },
            Wish::ChangeStatements => Outcome::ChangeStatements { text, by },
            Wish::ChangeSpec => Outcome::ChangeSpec { text, by },
            Wish::RedoCode => Outcome::RedoCode { text, by },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitDecision {
    pub unit: String,
    /// The number of the text that the owner read (duty T1).
    pub text: u64,
    pub decision: Wish,
    #[serde(default)]
    pub why: String,
}

/// A decision that a run took, or why it changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TakenDecision {
    #[serde(flatten)]
    pub decision: UnitDecision,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_taken: Option<String>,
}

/// Why this decision would not count now, in plain words.
pub(crate) fn does_not_count(at: &LoopState, d: &UnitDecision) -> Option<String> {
    if d.decision.needs_why() && d.why.trim().is_empty() {
        return Some("the next session needs your reason: add --why".into());
    }
    if d.text != at.text {
        return Some(format!(
            "it is about text {}, and the unit works on text {}: read that one first",
            d.text, at.text
        ));
    }
    let stage = at.stage.as_str();
    let has_code = matches!(stage, "Code" | "CodeReview" | "BranchCheck" | "Done");
    match d.decision {
        Wish::Approve if at.approved => Some("this text is approved already".into()),
        Wish::Approve if !has_code => Some("the attack and the review of this text are not done".into()),
        Wish::MoreRounds if !matches!(stage, "Attack" | "Kill") || at.rounds_left > 0 => {
            Some("the unit does not ask for more attack rounds".into())
        }
        Wish::RedoCode if !has_code => Some("the unit has no code yet".into()),
        _ => None,
    }
}

fn path_of(repo: &Path, unit: &str) -> PathBuf {
    // `pdd answer` leaves `.json` files in the same directory.
    repo.join(LEFT_ANSWERS).join(format!("{unit}.decision"))
}

/// Leave the decision for the run. Returns the decision that it replaces, when no run took that one.
pub fn leave_decision(repo: &Path, d: &UnitDecision) -> Result<Option<UnitDecision>, String> {
    let states = unit_states(repo)?;
    let state = states.get(&d.unit).ok_or_else(|| format!("the unit '{}' did not start yet", d.unit))?;
    if let Some(why) = does_not_count(&state.at, d) {
        return Err(why);
    }
    let path = path_of(repo, &d.unit);
    let old = read(&path)?;
    let part = path.with_extension("part");
    let text = serde_json::to_vec_pretty(d).map_err(|e| e.to_string())?;
    // The driver reads only whole files.
    fs::create_dir_all(repo.join(LEFT_ANSWERS))
        .and_then(|()| fs::write(&part, text))
        .and_then(|()| fs::rename(&part, &path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(old)
}

fn read(path: &Path) -> Result<Option<UnitDecision>, String> {
    match fs::read(path) {
        Ok(text) => serde_json::from_slice(&text).map(Some).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The decision that waits for this unit.
pub(crate) fn left_decision(repo: &Path, unit: &str) -> Result<Option<UnitDecision>, String> {
    Ok(read(&path_of(repo, unit))?.filter(|d| d.unit == unit))
}

/// Remove the decision, after the log holds what became of it. A crash in between gives it a second time, and then it
/// does not count, or it asks for the same change again.
pub(crate) fn remove_decision(repo: &Path, unit: &str) -> Result<(), String> {
    let path = path_of(repo, unit);
    fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdd_core::unit_loop::decide::after;

    /// The plain words must agree with the core, or the command would accept a decision that then changes nothing.
    #[test]
    fn a_decision_that_the_command_accepts_changes_the_unit() {
        let stages =
            ["Spec", "Statements", "Attack", "Kill", "StatementReview", "Code", "CodeReview", "BranchCheck", "Done"];
        let mut accepted = 0;
        for stage in stages {
            for (approved, rounds_left, text) in [(false, 0, 7), (true, 3, 7), (false, 3, 7), (false, 3, 6)] {
                let at = LoopState { stage: stage.into(), text: 7, approved, rounds_left, send_backs_left: 1 };
                for decision in Wish::ALL {
                    let d = UnitDecision { unit: "u".into(), text, decision, why: "because".into() };
                    let next = LoopState::of(&after(5, at.core().unwrap(), decision.outcome(text)));
                    let counts = does_not_count(&at, &d).is_none();
                    // A finished unit is approved, so its approval never comes a second time.
                    let odd = stage == "Done" && !approved;
                    assert!(odd || counts == (next != at), "{at:?} {d:?}");
                    accepted += u32::from(counts);
                }
            }
        }
        assert!(accepted > 40);
        let at = LoopState { stage: "Code".into(), text: 7, approved: false, rounds_left: 1, send_backs_left: 1 };
        let d = UnitDecision { unit: "u".into(), text: 7, decision: Wish::ChangeSpec, why: " ".into() };
        assert!(does_not_count(&at, &d).unwrap().contains("--why"));
    }
}
