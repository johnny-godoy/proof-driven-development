//! What the driver keeps for one unit, and the operation of its next step (proposal 0014, sections 1 and 2).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides which work comes next and what a result
//! changes (`pdd_core::unit_loop::decide`, PROVEN ON CODE).
//!
//! The state of a unit is in no file of its own: it is the last entry for the unit in the log. So one write stores it, a
//! crash finds the old state or the new one, and the hash chain of the log covers it (duty T10 of the unit `unit_loop`).

use crate::config::{read_unit, Operation, Unit};
use crate::git::{entry_type, git_bytes, git_line};
use crate::operation::log_path;
use crate::receipts::log_contents;
use crate::unit_branch::{directories, may_change_paths, Position};
use crate::waits::{is_in, Files};
use pdd_core::unit_loop::spec::{LoopUnit, Stage, Work};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The kinds of the steps that have gates.
pub(crate) const KINDS: [&str; 5] = ["unit-spec", "unit-statements", "unit-attack", "unit-kill", "unit-code"];

/// Where the unit is, as the log holds it. `LoopUnit` of the core has no text form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoopState {
    pub stage: String,
    pub text: u64,
    pub approved: bool,
    pub rounds_left: u32,
    pub send_backs_left: u32,
}

impl LoopState {
    pub(crate) fn of(u: &LoopUnit) -> LoopState {
        let stage = match u.stage {
            Stage::Spec => "Spec",
            Stage::Statements => "Statements",
            Stage::Attack => "Attack",
            Stage::Kill => "Kill",
            Stage::StatementReview => "StatementReview",
            Stage::Code => "Code",
            Stage::CodeReview => "CodeReview",
            Stage::BranchCheck => "BranchCheck",
            Stage::Done => "Done",
        };
        LoopState {
            stage: stage.into(),
            text: u.text,
            approved: u.approved,
            rounds_left: u.rounds_left,
            send_backs_left: u.send_backs_left,
        }
    }

    pub(crate) fn core(&self) -> Result<LoopUnit, String> {
        let stage = match self.stage.as_str() {
            "Spec" => Stage::Spec,
            "Statements" => Stage::Statements,
            "Attack" => Stage::Attack,
            "Kill" => Stage::Kill,
            "StatementReview" => Stage::StatementReview,
            "Code" => Stage::Code,
            "CodeReview" => Stage::CodeReview,
            "BranchCheck" => Stage::BranchCheck,
            "Done" => Stage::Done,
            other => return Err(format!("the log names an unknown stage '{other}'")),
        };
        Ok(LoopUnit {
            stage,
            text: self.text,
            approved: self.approved,
            rounds_left: self.rounds_left,
            send_backs_left: self.send_backs_left,
        })
    }
}

/// What the driver stores for one unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitState {
    #[serde(rename = "loop")]
    pub at: LoopState,
    /// The commit that the unit started from. Its gates and their controls come from it, and so does the unit file.
    pub start: String,
    /// The commit of the unit branch: the work of every step that passed.
    pub commit: String,
    /// The number of the current step, from 1.
    pub step: u32,
    /// What the last attack round left open, for the kill writer.
    pub survivors: Option<String>,
    /// For the path of a statement, the path of a mutant that it rejects, from the last attack round without a survivor.
    #[serde(default)]
    pub rejected: BTreeMap<String, String>,
    /// Why the unit came back, for the session of the next step. They stay until that step passes (duty T5).
    pub reasons: Vec<String>,
    /// Each review that no reviewer did, with the reason. The owner must know it.
    pub not_reviewed: Vec<String>,
    /// Reasons of the owner for the statement writer, while the spec writer still works.
    #[serde(default)]
    pub for_the_statements: Vec<String>,
    /// The commit with the statements that the owner reads and merges, from the end of their review on.
    #[serde(default)]
    pub statements: Option<String>,
    /// The owner said that every statement of the current text is right. The core hears it when they are merged too.
    #[serde(default)]
    pub said_yes: bool,
    /// The commit of the base branch when the driver took the last yes. It stays when the unit goes back.
    #[serde(default)]
    pub yes_at: Option<String>,
    /// The commit of the base branch that the last check of the branch has in it.
    #[serde(default)]
    pub base: Option<String>,
}

/// The last state of each unit in the log.
pub(crate) fn unit_states(repo: &Path) -> Result<BTreeMap<String, UnitState>, String> {
    let log = log_path(repo);
    let mut states = BTreeMap::new();
    if !log.exists() {
        return Ok(states);
    }
    for mut e in log_contents(&log).map_err(|p| format!("{}: {}", p.file, p.reason))? {
        if e["type"] == "unit" {
            let name = e["unit"].as_str().ok_or("the log has a unit with no name")?.to_string();
            let state =
                serde_json::from_value(e["state"].take()).map_err(|e| format!("the log, unit '{name}': {e}"))?;
            states.insert(name, state);
        }
    }
    Ok(states)
}

/// Whether the unit is finished, and its code is in `base`.
pub(crate) fn is_unit_merged(repo: &Path, id: &str, base: &str) -> Result<bool, String> {
    Ok(unit_states(repo)?.get(id).is_some_and(|s| s.at.stage == "Done" && is_in(repo, &s.commit, base)))
}

/// The text of `plan/units/<id>.toml` in a commit, or `None` when it is not there.
pub(crate) fn unit_text(repo: &Path, commit: &str, id: &str) -> Result<Option<String>, String> {
    file_text(repo, commit, &format!("plan/units/{id}.toml"))
}

/// The text of a file in a commit, or `None` when it is not there.
pub(crate) fn file_text(repo: &Path, commit: &str, path: &str) -> Result<Option<String>, String> {
    if entry_type(repo, commit, path)?.as_deref() != Some("blob") {
        return Ok(None);
    }
    let text = git_bytes(repo, &["show", &format!("{commit}:{path}")])?;
    String::from_utf8(text).map(Some).map_err(|_| format!("{path} is not UTF-8"))
}

/// The ids of the unit files in a commit.
pub(crate) fn unit_ids(repo: &Path, commit: &str) -> Result<Vec<String>, String> {
    let list = git_bytes(repo, &["ls-tree", "-z", "--name-only", commit, "--", "plan/units/"])?;
    let list = String::from_utf8(list).map_err(|_| "a file name in plan/units is not UTF-8")?;
    let id = |path: &str| Some(path.strip_prefix("plan/units/")?.strip_suffix(".toml")?.to_string());
    Ok(list.split('\0').filter_map(id).collect())
}

pub(crate) fn parse_unit(id: &str, text: &str) -> Result<Unit, String> {
    read_unit(Path::new(&format!("plan/units/{id}.toml")), text)
        .map_err(|ps| ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "))
}

/// What makes an operation a step of a unit.
#[derive(Debug, Clone)]
pub struct UnitStep {
    pub unit: Unit,
    pub position: Position,
    /// The commit that the unit started from.
    pub start: String,
    /// The commit of the unit branch when this step started.
    pub from: String,
}

impl UnitStep {
    /// The files that the unit holds, from its first step until the owner merges its work. The unit declares itself in a
    /// file next to its directory, and this list does not name it: else no two units could run at the same time.
    pub(crate) fn files(&self) -> Files {
        Files {
            inputs: self.unit.requirements.iter().chain(&self.unit.inputs).cloned().collect(),
            outputs: directories(&self.unit).into(),
        }
    }
}

/// The last check of the whole branch. It is a step with no session.
pub(crate) const CHECK: &str = "unit-check";

impl UnitState {
    /// A unit that starts from `commit`.
    pub(crate) fn new(at: LoopState, commit: &str) -> UnitState {
        UnitState {
            at,
            start: commit.into(),
            commit: commit.into(),
            step: 1,
            survivors: None,
            rejected: BTreeMap::new(),
            reasons: vec![],
            not_reviewed: vec![],
            for_the_statements: vec![],
            statements: None,
            said_yes: false,
            yes_at: None,
            base: None,
        }
    }
}

impl Operation {
    /// Whether this is a review of a unit. Such a step has no worker and no gates of its own.
    pub(crate) fn is_unit_review(&self) -> bool {
        self.step.as_ref().is_some_and(|s| s.position == Position::Reviewer) && self.kind != CHECK
    }
}

/// The position, the kind and a short name of the step that does this work, or `None` when no session does it.
fn step_of(work: &Work) -> Option<(Position, &'static str, &'static str)> {
    Some(match work {
        Work::WriteSpec => (Position::SpecWriter, "unit-spec", "spec"),
        Work::WriteStatements => (Position::StatementWriter, "unit-statements", "statements"),
        Work::AttackStatements => (Position::RedTeam, "unit-attack", "attack"),
        Work::KillSurvivors => (Position::KillWriter, "unit-kill", "kill"),
        Work::ReviewStatements => (Position::Reviewer, "unit-statement-review", "statement-review"),
        Work::WriteCode => (Position::Implementer, "unit-code", "code"),
        Work::ReviewCode => (Position::Reviewer, "unit-code-review", "code-review"),
        // Nobody works in this step, so the position only says that nothing may change.
        Work::CheckBranch => (Position::Reviewer, CHECK, "check"),
        Work::AskAfterLastRound | Work::WaitForApproval | Work::Finished => return None,
    })
}

/// The operation of the current step. The same state always gives the same operation, so a run after a crash finds the
/// record of the step again. The dot in its name keeps it apart from the operations of `plan/operations/`.
pub(crate) fn operation_of(
    repo: &Path,
    unit: &Unit,
    state: &UnitState,
    work: &Work,
) -> Result<Option<Operation>, String> {
    let Some((position, kind, name)) = step_of(work) else { return Ok(None) };
    let step = UnitStep { unit: unit.clone(), position, start: state.start.clone(), from: state.commit.clone() };
    let spec = format!("{}/spec.rs", unit.directory);
    let mut inputs = [vec![format!("plan/units/{}.toml", unit.id)], unit.requirements.clone()].concat();
    if entry_type(repo, &state.commit, &spec)?.is_some() {
        inputs.push(spec);
    }
    inputs.extend(unit.inputs.clone());
    Ok(Some(Operation {
        id: format!("{}.{}-{name}", unit.id, state.step),
        kind: kind.into(),
        position: position.name().into(),
        task: task(repo, unit, position, state)?,
        inputs,
        outputs: may_change_paths(unit, position),
        after: vec![],
        due: None,
        reason: None,
        repairs: None,
        added_waits: vec![],
        after_units: vec![],
        step: Some(Box::new(step)),
    }))
}

/// The task of a step in plain words. The agent file of the position says how to do it.
fn task(repo: &Path, unit: &Unit, position: Position, state: &UnitState) -> Result<String, String> {
    let name = unit.directory.rsplit('/').next().unwrap_or(&unit.directory);
    let does = match position {
        Position::SpecWriter => "Write the spec of this unit from its requirements",
        Position::StatementWriter => "Write and prove the statements of this unit",
        Position::RedTeam => "Attack the statements of this unit with new mutants",
        Position::KillWriter => "Kill every survivor of the last attack round, or prove that it is equal to the spec",
        Position::Implementer => "Write the code of this unit, and prove that it ensures every statement",
        Position::Reviewer if state.at.stage == "BranchCheck" => "Check the whole branch of this unit",
        Position::Reviewer if state.at.stage == "StatementReview" => {
            "Review the spec and the statements of this unit against its requirements"
        }
        Position::Reviewer => "Review the code of this unit against its requirements and its statements",
    };
    let mut parts = vec![format!(
        "{does}. The unit is `{name}`, in {}. What it does: {} Its functions: {}.",
        unit.directory,
        unit.purpose,
        unit.functions.join(", ")
    )];
    if position == Position::StatementWriter && entry_type(repo, &state.start, "docs/method.md")?.is_some() {
        let commit =
            git_line(repo, &["log", "-1", "--format=%H", &state.start, "--", "docs/method.md", "docs/method/"])?;
        parts.push(format!("The commit for `pdd-method-commit` is {commit}."));
    }
    if position == Position::Reviewer {
        let which = if state.at.stage == "StatementReview" {
            "`spec: ` or `statements: `"
        } else {
            "`spec: `, `statements: ` or `code: `"
        };
        parts.push(format!(
            "Start each finding with the part that must change: {which}. The driver sends the unit back to the writer of that \
             part. The word `security: ` of a security finding comes after it. A fault of the code that the statements allow is \
             a finding about the statements."
        ));
    }
    if let Some(survivors) = state.survivors.as_ref().filter(|_| position == Position::KillWriter) {
        parts.push(format!("What the last attack round left open:\n{survivors}"));
    }
    if !state.reasons.is_empty() {
        parts.push(format!("The unit came back to this step, for these reasons:\n{}", state.reasons.join("\n")));
    }
    Ok(parts.join("\n\n"))
}
