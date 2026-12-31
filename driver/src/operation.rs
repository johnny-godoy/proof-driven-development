//! The steps of one operation: what the driver stores for it, how it hands an event to the verified core, and what it
//! does before and after each session and each gate run (proposal 0009; proposal 0010). `run.rs` decides which step
//! comes next, for one operation or for the whole plan.
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The driver asks `pdd_core::events::filter::filtered_step`
//! for each event: the core drops an event of an older phase, refuses a phase it never gave, or steps the state
//! machine and gives the new state, the action and the new filter in one value. The driver then appends the event,
//! with the state it leads to, to the log, stores the operation and its filter, and only then does what the action
//! asks (review finding H4: store before acting). A crash between the two writes leaves a log entry ahead of the
//! record, never a step the log does not show.
//!
//! At start the driver checks the whole log with `verify_log` and takes `plan/lock`, so a changed log or a second
//! driver stops it.
//!
//! What the driver does not do yet, and why:
//! - A planner looks only at a stuck task, and once (`planner.rs`). Every other block writes the event to `plan/pending.jsonl` for the
//!   owner.
//! - No push and no CI: "Push the branch, start CI and the reviewer" runs the gates of the kind on the committed
//!   worktree, and then a reviewer session (`review.rs`). Done means that the gates passed and the reviewer has no
//!   finding, or that no reviewer started (decision 0009), and then the driver says so. The driver never merges: the
//!   owner's merge lands the branch.
//! - No read isolation: the session's worktree sits inside the repository, and nothing stops a session from writing
//!   outside it, also in the worktree of another session. The driver detects a change of `plan/`, the main checkout's
//!   commit and `git status`, and the shared git configuration and hooks (`own_writes.rs`), and the result is then
//!   invalid, which blocks. A sandbox comes later.
//! - The receipt's `model` is the worker command, and `tool_versions` names the plugin that has the agent file and the
//!   program that the gate's command starts, not the tools that this program starts itself.

use crate::agent_files::{AgentFile, AgentUsed};
use crate::answer::{decisions, mistakes, settles, unknown_findings, Answer, Decision, OwnerRules};
use crate::changes::{allowed_outputs, forbidden_changes};
use crate::config::{Config, GateFile, Operation, Place};
use crate::gates::{clone_at, input_sha256, program_versions, result_name, run_kind, KindRun, Places, TempDir};
use crate::git::{git, git_line};
use crate::own_writes::{OwnWrites, CONTROLS};
use crate::postponed::{commit_driver_files, driver_files, new_id, wrong_after, Postponed};
use crate::receipts::{log_contents, verify_log, Receipt};
use crate::repair::{Answered, Repair};
use crate::unit_branch::{same_files_with_message, session_folder, take_changes, NotTaken};
use crate::unit_state::{UnitStep, CHECK};
use crate::waits::{read_plan, Files, Wait};
use crate::worker::{
    create_worktree, event_of, remove_worktree, write_session_files, Brief, WorkerEnd, AGENT_COPY, SCHEMA_COPY,
    SESSION_FILES, UNIT,
};
use pdd_core::events::filter::filtered_step;
use pdd_core::events::spec::{Filter, FilteredStep, Refusal, Tag};
use pdd_core::gate_plan::spec::Verdict;
use pdd_core::machine::spec::{Action, Event, Facts, Op, OpState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// One attempt whose gates failed: which ones, and what they said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateFailure {
    pub gates: Vec<String>,
    pub log: String,
}

/// A brief holds the logs of at most this many attempts before the last one, so that it stays short.
const EARLIER_LOGS: usize = 3;

/// What the driver stores for one operation, in `plan/ops/<operation>.json`: the machine's operation, the filter of
/// the event filter, and what the next attempt needs. The driver writes it before it acts on a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpRecord {
    pub operation: String,
    pub kind: String,
    pub state: String,
    pub retries_left: u8,
    pub blocks: u8,
    /// The live phase of the event filter (decision 0008).
    pub phase: u32,
    /// The failure log of the last attempt, for the next brief ("Attach the failure log to the next brief").
    pub failure_log: Option<String>,
    /// Each attempt whose gates failed since the last one that passed them, the oldest first. The last one is also in
    /// `failure_log` until something else replaces it there.
    #[serde(default)]
    pub gate_failures: Vec<GateFailure>,
    /// The worktree of the live session, once git made it.
    pub worktree: Option<String>,
    /// The commit that the operation started from. The gates and their controls come from it, not from the
    /// session's branch (proposal 0010, part 2). A hash names one content, so no session can change what it holds.
    /// It stays the same for every attempt, so a forbidden change of an earlier attempt still counts.
    pub base: Option<String>,
    /// The last commit of the operation's work. The next attempt starts from it, so no work is lost.
    #[serde(default)]
    pub last_commit: Option<String>,
    /// The findings of the review that led to the open block. They stay until an answer settles them.
    #[serde(default)]
    pub findings: Vec<Finding>,
    /// Why no reviewer session started for the last commit that passed the gates (decision 0009). `None` when one did.
    #[serde(default)]
    pub no_reviewer: Option<String>,
    /// What the last worker session said about its change, for the text of the pull request. A reviewer never sees it.
    #[serde(default)]
    pub notes: Vec<String>,
    /// What that session was not sure about.
    #[serde(default)]
    pub concerns: Vec<String>,
    /// The owner's last answer, as the next session reads it.
    #[serde(default)]
    pub answer: Option<String>,
    /// Each finding that the owner decided, with the decision, for the next reviewer.
    #[serde(default)]
    pub decided: Vec<String>,
    /// Each finding that the owner postponed. Its task file goes on the branch of this operation.
    #[serde(default)]
    pub postponed: Vec<Postponed>,
    /// Each repair of the plan for this operation, the oldest first (proposal 0023). Its new tasks count from now on, and their
    /// files go on the branch of this operation.
    #[serde(default)]
    pub repairs: Vec<Repair>,
    /// Each question that pdd answered with a decision of the owner, the oldest first.
    #[serde(default)]
    pub answered: Vec<Answered>,
    /// How many repairs since the last answer of the owner. The core refuses a second one.
    #[serde(default)]
    pub repaired: u32,
    /// The files that the operation holds, from the step that starts its first session. No other operation that needs one
    /// of them starts until this one is merged or cancelled.
    #[serde(default)]
    pub held: Option<Files>,
    /// The length of the log when the operation took or reserved its files. It gives the order in which operations did so.
    #[serde(default)]
    pub held_since: Option<u64>,
    /// The owner reopened the operation, and it starts from the base branch. Until its new session starts, `held` is only a
    /// reservation (decision 0010).
    #[serde(default)]
    pub reopened: bool,
    /// Why the owner reopened it. Each later session reads it, also after the owner answers a question.
    #[serde(default)]
    pub why_reopened: Option<String>,
    /// The agent file of the last worker session, for the receipts of its commit.
    #[serde(default)]
    pub agent: Option<AgentUsed>,
    /// The mark of the live session or gate run. The driver stores it before the start, so after a crash it finds the
    /// processes and stops them.
    #[serde(default)]
    pub running: Option<String>,
    /// For a step of a unit: the id of the unit.
    #[serde(default)]
    pub unit: Option<String>,
    /// For an attack that passed: what the statements do not kill yet, or `None` when the whole round had no survivor.
    #[serde(default)]
    pub survivors: Option<String>,
    /// For an attack that passed: for the path of a statement, the path of a mutant that it rejects, as the gate of the
    /// whole round printed them.
    #[serde(default)]
    pub rejected: BTreeMap<String, String>,
    /// For the last check of a unit: every gate that did not pass said "fail", so the fault is in the work.
    #[serde(default)]
    pub fault_in_the_work: bool,
    /// For a review of a unit: the findings that the owner accepted in the last answer. They send the unit back.
    #[serde(default)]
    pub accepted: Vec<String>,
    /// The block the owner must answer, set by the step that routes it, so a restart can write the pending entry
    /// again.
    pub pending: Option<Pending>,
}

impl OpRecord {
    /// An operation that never ran.
    pub(crate) fn new(op: &Operation, retries_left: u8) -> OpRecord {
        OpRecord {
            operation: op.id.clone(),
            kind: op.kind.clone(),
            state: "Planned".into(),
            retries_left,
            blocks: 0,
            phase: 0,
            failure_log: None,
            gate_failures: vec![],
            worktree: None,
            base: None,
            last_commit: None,
            findings: vec![],
            no_reviewer: None,
            notes: vec![],
            concerns: vec![],
            answer: None,
            decided: vec![],
            postponed: vec![],
            repairs: vec![],
            answered: vec![],
            repaired: 0,
            held: None,
            held_since: None,
            reopened: false,
            why_reopened: None,
            agent: None,
            running: None,
            unit: op.step.as_ref().map(|s| s.unit.id.clone()),
            survivors: None,
            rejected: BTreeMap::new(),
            fault_in_the_work: false,
            accepted: vec![],
            pending: None,
        }
    }

    /// The next session starts from the base branch and holds nothing yet.
    pub(crate) fn forget_work(&mut self) {
        self.base = None;
        self.last_commit = None;
        self.worktree = None;
        self.failure_log = None;
        self.gate_failures.clear();
        self.held = None;
        self.held_since = None;
    }

    /// What went wrong so far, for the brief of the next session: the last log, then the earlier attempts whose gates
    /// failed. When the last two attempts failed at the same gate, it asks for what both assumed (proposal 0013, row 5).
    pub(crate) fn failures_so_far(&self) -> Option<String> {
        let last = self.failure_log.clone()?;
        let mut earlier = self.gate_failures.as_slice();
        if earlier.last().is_some_and(|f| f.log == last) {
            earlier = &earlier[..earlier.len() - 1];
        }
        let mut parts = vec![last];
        if let [.., before, now] = self.gate_failures.as_slice() {
            let both: Vec<&str> = now.gates.iter().filter(|g| before.gates.contains(g)).map(String::as_str).collect();
            if !both.is_empty() {
                parts.push(format!(
                    "The last two attempts failed at the same gate: {}. Before you write another fix, write down what both \
                     attempts assumed, and test that.",
                    both.join(", ")
                ));
            }
        }
        let shown = earlier.len().min(EARLIER_LOGS);
        if shown < earlier.len() {
            parts.push(format!("{} older attempts failed too. Their logs are left out.", earlier.len() - shown));
        }
        for (i, f) in earlier.iter().enumerate().skip(earlier.len() - shown) {
            parts.push(format!("Failed attempt {} said:\n{}", i + 1, f.log));
        }
        Some(parts.join("\n\n"))
    }

    /// What the owner said, for the brief of the next session.
    fn words_of_the_owner(&self) -> Option<String> {
        let why = self.why_reopened.as_ref().map(|w| format!("The owner reopened this operation. The reason: {w}"));
        let said: Vec<String> = why.into_iter().chain(self.answer.clone()).collect();
        (!said.is_empty()).then(|| said.join("\n"))
    }
}

/// One finding of a review. The driver numbers the findings of a review from 1, so no two share a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub number: u32,
    pub text: String,
}

/// A block for the owner: the event that blocked and where the machine routes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub event: String,
    pub route: String,
    /// What the owner must do, in plain words.
    pub why: String,
}

/// How a run of the driver ended.
#[derive(Debug, PartialEq, Eq)]
pub enum RunEnd {
    /// The operation is Done: the gates passed, and the reviewer has no finding or no reviewer ran. The commit waits for
    /// the owner's merge. `no_reviewer` says why nobody reviewed it.
    Done { commit: Option<String>, no_reviewer: Option<String> },
    /// The operation is Blocked; the event is in `plan/pending.jsonl`.
    Blocked { phase: u32 },
    /// The operation is Done, and it changed nothing. When nobody reviewed that, the reason.
    NoChange { no_reviewer: Option<String> },
    /// The operation is Done, and its commit is in the base branch. Nothing is left to do.
    Merged { commit: Option<String> },
    /// The operation is Done, and pdd added it for another one. Its commit comes with the pull request of that one.
    Part { of: String, commit: Option<String> },
    /// The operation cannot start yet, for these reasons.
    Waiting(Vec<Wait>),
    /// The operation was cancelled.
    Cancelled,
    /// The driver could not go on with this operation, for example because git failed. Its state did not change.
    Failed(String),
    /// The driver stopped without a move of the machine, for the reason given.
    Stopped(String),
}

/// What the loop needs besides the configuration.
pub struct Settings {
    /// The command that starts a worker session; the prompt is added as its last argument.
    pub worker_command: Vec<String>,
    pub worker_timeout: Duration,
    /// Where a session runs. The command counts only for `Here`.
    pub place: Place,
    /// The longest time one gate command may run.
    pub gate_timeout: Duration,
    /// The `model` field of each receipt.
    pub model: String,
}

fn state_name(s: &OpState) -> &'static str {
    match s {
        OpState::Planned => "Planned",
        OpState::Ready => "Ready",
        OpState::Running => "Running",
        OpState::Gating => "Gating",
        OpState::Blocked => "Blocked",
        OpState::Done => "Done",
        OpState::Cancelled => "Cancelled",
    }
}

pub(crate) fn state_of(name: &str) -> Option<OpState> {
    Some(match name {
        "Planned" => OpState::Planned,
        "Ready" => OpState::Ready,
        "Running" => OpState::Running,
        "Gating" => OpState::Gating,
        "Blocked" => OpState::Blocked,
        "Done" => OpState::Done,
        "Cancelled" => OpState::Cancelled,
        _ => return None,
    })
}

pub(crate) fn event_name(e: &Event) -> &'static str {
    match e {
        Event::PredecessorFinished => "PredecessorFinished",
        Event::SlotAssigned => "SlotAssigned",
        Event::ResultFileWritten => "ResultFileWritten",
        Event::NeedInfo => "NeedInfo",
        Event::TimeoutOrBudgetSpent => "TimeoutOrBudgetSpent",
        Event::AllGatesPass => "AllGatesPass",
        Event::GateFails => "GateFails",
        Event::AnswerOrRepairApplied => "AnswerOrRepairApplied",
        Event::UpstreamStatementReopens => "UpstreamStatementReopens",
        Event::RepairRemovesNode => "RepairRemovesNode",
    }
}

fn action_name(a: &Action) -> &'static str {
    match a {
        Action::AddToReadySet => "AddToReadySet",
        Action::CreateWorktreeAndStartSession => "CreateWorktreeAndStartSession",
        Action::PushBranchStartCiAndReviewer => "PushBranchStartCiAndReviewer",
        Action::RouteEvent { .. } => "RouteEvent",
        Action::StopSessionKeepWorktreeAndRoute { .. } => "StopSessionKeepWorktreeAndRoute",
        Action::MergeReleaseSuccessorsResolve => "MergeReleaseSuccessorsResolve",
        Action::AttachFailureLogToNextBrief => "AttachFailureLogToNextBrief",
        Action::RouteEventAndAskForSplit { .. } => "RouteEventAndAskForSplit",
        Action::Resolve => "Resolve",
        Action::MarkWorkForRedo => "MarkWorkForRedo",
        Action::StopSessionDeleteWorktree => "StopSessionDeleteWorktree",
        Action::Rejected => "Rejected",
    }
}

/// No fact holds. Each source sets the one that its own row reads.
pub(crate) const NO_FACTS: Facts = Facts {
    all_predecessors_done: false,
    free_capacity: false,
    schema_valid: false,
    every_finding_disposed: false,
    repair_valid: false,
};

/// Whether an operation id is safe in a file name and a branch name.
pub(crate) fn valid_operation(op: &str) -> bool {
    !op.is_empty()
        && !op.starts_with('.')
        && !op.starts_with('-')
        && op.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !op.contains("..")
}

pub(crate) fn record_path(repo: &Path, operation: &str) -> PathBuf {
    repo.join("plan").join("ops").join(format!("{operation}.json"))
}

/// Read the stored record of `operation`, or `None` when it has none yet.
pub fn load_record(repo: &Path, operation: &str) -> Result<Option<OpRecord>, String> {
    let path = record_path(repo, operation);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Write the record through a temporary file and a rename, so a crash leaves the old record or the new one, never
/// half of one.
pub fn store_record(repo: &Path, record: &OpRecord) -> Result<(), String> {
    let path = record_path(repo, &record.operation);
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(record).map_err(|e| e.to_string())?;
    fs::write(&tmp, text + "\n").and_then(|_| fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn nonce() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub(crate) fn log_path(repo: &Path) -> PathBuf {
    repo.join("plan").join("events.jsonl")
}

/// What the core did with one event.
pub enum Stepped {
    /// The machine stepped; the record is stored and the event logged. The action is what the driver does next.
    Moved(Action),
    /// The event's phase is older than the live one; nothing changed.
    Dropped,
    /// The core refused the event; nothing changed.
    Refused(Refusal),
}

/// Hand one event, tagged with the phase of its source, to the core. On a step, store the new record before
/// returning the action. Every outcome is logged, a drop and a refusal included. The loop calls this for its own
/// events; a later event source (the orchestrator, CI) calls it too.
pub fn deliver(
    writes: &mut OwnWrites,
    record: &mut OpRecord,
    tag_phase: u32,
    ev: Event,
    f: Facts,
) -> Result<Stepped, String> {
    let state =
        state_of(&record.state).ok_or_else(|| format!("the record names an unknown state '{}'", record.state))?;
    let op = Op { state, retries_left: record.retries_left, blocks: record.blocks };
    let name = event_name(&ev);
    let out = filtered_step(Filter { phase: record.phase }, op, Tag { phase: tag_phase }, ev, f);
    let mut next = record.clone();
    let (outcome, stepped) = match out {
        FilteredStep::Dropped => ("dropped", Stepped::Dropped),
        FilteredStep::Refused { reason } => ("refused", Stepped::Refused(reason)),
        FilteredStep::Stepped { result, filter } => {
            next.state = state_name(&result.op.state).to_string();
            next.retries_left = result.op.retries_left;
            next.blocks = result.op.blocks;
            next.phase = filter.phase;
            next.pending = match &result.action {
                Action::RouteEvent { .. }
                | Action::StopSessionKeepWorktreeAndRoute { .. }
                | Action::RouteEventAndAskForSplit { .. } => Some(Pending {
                    event: name.into(),
                    route: action_name(&result.action).into(),
                    why: why_blocked(name, record),
                }),
                _ => None,
            };
            ("stepped", Stepped::Moved(result.action))
        }
    };
    let action = match &stepped {
        Stepped::Moved(a) => action_name(a),
        _ => "",
    };
    let entry = json!({
        "type": "event", "operation": next.operation, "tag": tag_phase, "event": name, "outcome": outcome,
        "state": next.state, "phase": next.phase, "action": action, "time": now(),
    });
    // The log first, then the record: a crash between them leaves the log one step ahead, never behind.
    writes.log(&entry)?;
    if let Stepped::Moved(_) = stepped {
        writes.store(&next)?;
        *record = next;
    }
    Ok(stepped)
}

/// What the owner must do about a block, in plain words.
fn why_blocked(event: &str, record: &OpRecord) -> String {
    let log = record.failure_log.clone().unwrap_or_default();
    match event {
        "AllGatesPass" if record.findings.is_empty() => format!("The gates pass, but the review is not valid: {log}"),
        "AllGatesPass" => {
            let list: Vec<String> = record.findings.iter().map(|f| format!("{}. {}", f.number, f.text)).collect();
            format!("The gates pass, and the reviewer has findings:\n{}", list.join("\n"))
        }
        "GateFails" => format!("A gate fails and no retry is left:\n{log}"),
        "NeedInfo" => format!("The session asks for information, failed, or lists a deviation:\n{log}"),
        "TimeoutOrBudgetSpent" => {
            format!("The session ran past its timeout. Its worktree is kept.\n{log}").trim_end().into()
        }
        "ResultFileWritten" if !log.is_empty() => log,
        "ResultFileWritten" => "The session left no valid result file.".into(),
        other => format!("The event {other} blocked the operation."),
    }
}

/// Add the block of `record` to `plan/pending.jsonl`, unless an entry for the same operation and phase is there.
/// Safe to do twice, so a restart writes it when a crash came between the step and this write.
pub(crate) fn write_pending(writes: &mut OwnWrites, record: &OpRecord) -> Result<(), String> {
    let Some(p) = &record.pending else { return Ok(()) };
    let path = writes.repo().join("plan").join("pending.jsonl");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let already = existing.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).any(|v| {
        v["operation"].as_str() == Some(record.operation.as_str()) && v["phase"].as_u64() == Some(record.phase as u64)
    });
    if already {
        return Ok(());
    }
    let line = json!({
        "operation": record.operation, "phase": record.phase, "event": p.event, "route": p.route, "why": p.why,
        "worktree": record.worktree, "time": now(),
    });
    writes.pending(&line.to_string())
}

/// Commit what the worktree holds on its branch, so the gates run on a commit and the branch exists for the owner.
/// The brief and the result files are left out. Nothing to commit is no error. Returns the commit.
///
/// `shown_by` says how the change is shown. A retry can add only that, so it then makes a commit without a change. `base` is the
/// commit that the operation started from.
fn commit_worktree(
    repo: &Path,
    worktree: &Path,
    operation: &str,
    phase: u32,
    base: &str,
    shown_by: Option<&str>,
) -> Result<Committed, String> {
    // A session that the driver killed in the middle of a git command leaves its lock. Every process of it is dead now.
    let name = worktree.file_name().unwrap_or_default();
    let git_dir = repo.join(git_line(repo, &["rev-parse", "--git-common-dir"])?);
    let _ = fs::remove_file(git_dir.join("worktrees").join(name).join("index.lock"));
    // A session can delete the worktree's `.git` file. Git would then find the main checkout, one level up.
    let top = git_line(worktree, &["rev-parse", "--show-toplevel"])?;
    if fs::canonicalize(&top).ok() != fs::canonicalize(worktree).ok() {
        return Err(format!("{} is no longer a git worktree", worktree.display()));
    }
    let git = |args: &[&str]| {
        git(worktree)
            .args(["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"])
            .args(args)
            .output()
            .map_err(|e| format!("git {args:?}: {e}"))
    };
    let ours = SESSION_FILES.iter().chain(&[".pdd/result-*"]).map(|p| format!(":(exclude){p}")).collect::<Vec<_>>();
    let ours: Vec<&str> = ours.iter().map(String::as_str).collect();
    let add = git(&[&["add", "-A", "--", "."], &ours[..]].concat())?;
    if !add.status.success() {
        return Err(format!("git add: {}", String::from_utf8_lossy(&add.stderr)));
    }
    let missing = shown_by.filter(|line| {
        line.starts_with("evidence/")
            && !git_line(worktree, &["ls-files", "-s", "--", line]).is_ok_and(|l| l.starts_with("100"))
    });
    let shown_by = shown_by.filter(|_| missing.is_none());
    let head = git_line(worktree, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    if !git(&["diff", "--cached", "--quiet"])?.status.success() || (shown_by.is_some() && head != base) {
        let msg = message(operation, phase, shown_by);
        let commit = git(&["commit", "-q", "--no-verify", "--allow-empty", "-m", &msg])?;
        if !commit.status.success() {
            return Err(format!("git commit: {}", String::from_utf8_lossy(&commit.stderr)));
        }
    }
    let commit = git_line(worktree, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    Ok(Committed { commit, missing: missing.map(no_script) })
}

struct Committed {
    commit: String,
    /// Why the driver left the line `Shown-By` out. In the history, a wrong line would fail each later attempt too.
    missing: Option<String>,
}

fn no_script(line: &str) -> String {
    format!("shown_by names {line}, and the work has no such file")
}

/// The message of a commit of the driver.
fn message(operation: &str, phase: u32, shown_by: Option<&str>) -> String {
    let line = shown_by.map(|s| format!("\n\nShown-By: {s}")).unwrap_or_default();
    format!("pdd: {operation}, phase {phase}{line}")
}

/// What a session needs to start.
#[derive(Clone)]
pub(crate) struct Start {
    pub(crate) dir: PathBuf,
    pub(crate) brief_path: PathBuf,
    pub(crate) brief: Brief,
    pub(crate) mark: String,
    /// The folder of a step of a unit. It goes away when the driver took the work out of it.
    pub(crate) _folder: Option<Arc<TempDir>>,
}

/// A name for the processes of the next session or gate run. It has only letters, digits, '-', '_' and '.', because `ps`
/// can show other characters differently.
pub(crate) fn new_mark(record: &OpRecord) -> String {
    format!("pdd-{}-{}-{}", record.operation, record.phase, nonce())
}

/// The commands of the gates that will judge this step, as the session can run them in its own folder.
fn checks_of(op: &Operation, gates: &[GateFile], folder: &Path) -> Option<String> {
    let mut commands = Vec::new();
    for gate in gates.iter().filter(|g| op.step.is_some() && g.kinds.contains(&op.kind)) {
        let words: Vec<String> = gate.command.iter().map(|w| w.replace("{base}/", "")).collect();
        let is_there = |(old, new): (&String, &String)| old == new || folder.join(new).exists();
        if gate.command.iter().zip(&words).all(is_there) {
            commands.push(format!("`{}`", words.join(" ")));
        }
    }
    let list = commands.join(" and ");
    (!commands.is_empty())
        .then(|| format!("Before you end, run in your folder: {list}. The driver runs the same check."))
}

/// Prepare the worker session of the live phase: its worktree and its brief. A new worktree starts from `head`, or from
/// the last commit of the operation. The record names the session before it starts.
pub(crate) fn begin_session(
    writes: &mut OwnWrites,
    op: &Operation,
    record: &mut OpRecord,
    s: &Settings,
    agent: &AgentFile,
    gates: &[GateFile],
    head: &str,
) -> Result<Start, String> {
    let phase = record.phase;
    let folder = match &op.step {
        Some(step) => {
            Some(Arc::new(session_folder(writes.repo(), &step.unit, step.position, &commit_of(record, step))?))
        }
        None => None,
    };
    let worktree = match &folder {
        Some(folder) => folder.path().to_path_buf(),
        None => start_worktree(writes, record, head)?,
    };
    let task = [Some(op.task.clone()), checks_of(op, gates, &worktree)].into_iter().flatten().collect::<Vec<_>>();
    let brief = Brief {
        operation: record.operation.clone(),
        kind: record.kind.clone(),
        phase,
        unit: record.unit.clone(),
        position: op.position.clone(),
        agent_file: AGENT_COPY.into(),
        task: task.join("\n\n"),
        inputs: op.inputs.clone(),
        outputs: op.outputs.clone(),
        // A new name on every start, so the result of a session that outlived a crash never counts.
        result_file: format!(".pdd/result-{phase}-{}.json", nonce()),
        result_schema: SCHEMA_COPY.into(),
        budget_seconds: s.worker_timeout.as_secs(),
        failure_log: record.failures_so_far(),
        answer: record.words_of_the_owner(),
        change: None,
        decided: record.decided.clone(),
    };
    let brief_path = write_session_files(&worktree, &brief, &agent.text)
        .map_err(|ps| ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "))?;
    let mark = new_mark(record);
    record.agent = Some(agent.used.clone());
    record.running = Some(mark.clone());
    writes.store(record)?;
    Ok(Start { dir: worktree, brief_path, brief, mark, _folder: folder })
}

/// The commit that the next session of a step starts from: the work of its earlier attempts, or the unit branch.
fn commit_of(record: &OpRecord, step: &UnitStep) -> String {
    record.last_commit.clone().unwrap_or_else(|| step.from.clone())
}

/// Take the work out of the folder of a step. Its branch keeps the commit, also when the gates fail. Returns the commit,
/// or each reason why the work does not count.
fn take_step(
    repo: &Path,
    step: &UnitStep,
    record: &OpRecord,
    start: &Start,
    shown_by: Option<&str>,
) -> Result<String, Vec<String>> {
    let old = commit_of(record, step);
    // No step of a unit writes a script, so it must be there already.
    let is_there = |line: &str| git_line(repo, &["ls-tree", &old, "--", line]).is_ok_and(|l| l.starts_with("100"));
    if let Some(line) = shown_by.filter(|line| line.starts_with("evidence/") && !is_there(line)) {
        return Err(vec![no_script(line)]);
    }
    let message = message(&record.operation, start.brief.phase, shown_by);
    let commit = take_changes(repo, &step.unit, step.position, &step.from, &old, &start.dir, &message);
    let commit = commit.map_err(|why| match why {
        NotTaken::Forbidden(list) => list,
        NotTaken::Failed(why) => vec![why],
    })?;
    // A retry can add only how the change is shown.
    let commit = if commit == old && old != step.from && shown_by.is_some() {
        same_files_with_message(repo, &old, &message).map_err(|why| vec![why])?
    } else {
        commit
    };
    let branch = format!("refs/heads/pdd/{}/{}", record.operation, start.brief.phase);
    git_line(repo, &["update-ref", &branch, &commit]).map_err(|why| vec![why])?;
    Ok(commit)
}

/// Commit the work of a session that ended, and return its event and the fact "Schema valid". A result counts only when
/// the operation allows each changed path, and when nothing outside changed: `changed` says what did.
pub(crate) fn finish_session(
    writes: &mut OwnWrites,
    op: &Operation,
    record: &mut OpRecord,
    start: &Start,
    end: WorkerEnd,
    changed: Option<String>,
) -> Result<(Event, bool), String> {
    let repo = &writes.repo().to_path_buf();
    let (ev, schema_valid) = event_of(&end);
    let mut invalid: Vec<String> = changed.into_iter().collect();
    if let WorkerEnd::Result(r) = &end {
        record.notes = r.notes.clone();
        record.concerns = r.concerns.clone();
    }
    let shown_by = if let WorkerEnd::Result(r) = &end { r.shown_by.as_deref() } else { None };
    if let Some(step) = &op.step {
        match take_step(repo, step, record, start, shown_by) {
            Ok(commit) => record.last_commit = Some(commit),
            Err(why) => invalid.extend(why),
        }
    } else {
        let base = record.base.clone().ok_or("a session with no base commit")?;
        let own = driver_files(repo, op, record, &base)?;
        // They are there from an earlier attempt. The driver writes them again below, so a change by a session is lost.
        let outputs = [op.outputs.clone(), own.keys().cloned().collect()].concat();
        let outputs = allowed_outputs(repo, &base, &outputs)?;
        match commit_worktree(repo, &start.dir, &record.operation, start.brief.phase, &base, shown_by) {
            Ok(Committed { commit, missing }) => {
                invalid.extend(missing);
                invalid.extend(forbidden_changes(repo, &base, &commit, &outputs)?);
                let commit =
                    if invalid.is_empty() { commit_driver_files(repo, &op.id, &commit, &own)? } else { commit };
                let branch = format!("refs/heads/pdd/{}/{}", record.operation, start.brief.phase);
                git_line(repo, &["update-ref", &branch, &commit])?;
                record.last_commit = Some(commit);
            }
            Err(why) => invalid.push(why),
        }
    }
    record.running = None;
    match &end {
        WorkerEnd::NoValidResult(problems) => {
            invalid.extend(problems.iter().map(|p| format!("{}: {}", p.file, p.reason)));
        }
        WorkerEnd::NotStarted(p) => invalid.push(format!("{}: {}", p.file, p.reason)),
        WorkerEnd::Result(r) if matches!(ev, Event::NeedInfo) => {
            let lines = r.open_questions.iter().chain(&r.deviations).chain(&r.concerns).chain(&r.notes);
            record.failure_log = Some(lines.cloned().collect::<Vec<_>>().join("\n"));
        }
        _ => {}
    }
    if invalid.is_empty() {
        writes.store(record)?;
        return Ok((ev, schema_valid));
    }
    record.failure_log = Some(invalid.join("\n"));
    writes.store(record)?;
    // A timeout blocks by itself. Any other end of a session that broke a rule is an invalid result.
    let ev = if matches!(ev, Event::TimeoutOrBudgetSpent) { ev } else { Event::ResultFileWritten };
    Ok((ev, false))
}

fn worktree_path(repo: &Path, record: &OpRecord) -> PathBuf {
    repo.join(".pdd").join("work").join(format!("{}-{}", record.operation, record.phase))
}

/// The worktree of the live phase. A restart in Running finds the one that the crash left and uses it again (H4).
///
/// The record names the worktree only after git made it, so a crash halfway leaves a record with a base and no worktree.
/// The next start then removes the half-made one, whose missing files would else count as deletes.
fn start_worktree(writes: &mut OwnWrites, record: &mut OpRecord, head: &str) -> Result<PathBuf, String> {
    let path = worktree_path(writes.repo(), record);
    let name = path.display().to_string();
    if record.worktree.as_deref() == Some(name.as_str()) {
        if !path.is_dir() {
            return Err(format!("the worktree {name} of the live phase is gone"));
        }
        return Ok(path);
    }
    if record.worktree.is_none() && record.base.is_some() {
        remove_worktree(writes.repo(), &record.operation, record.phase)?;
    }
    let old = record.clone();
    let start = record.last_commit.clone().unwrap_or_else(|| head.to_string());
    record.base.get_or_insert(head.to_string());
    record.worktree = None;
    writes.store(record)?;
    if let Err(why) = create_worktree(writes.repo(), &record.operation, record.phase, &start) {
        // The path or the branch is not ours, for example of an operation with the same id whose record was removed. Put
        // the old record back, so the next start does not remove it.
        *record = old;
        writes.store(record)?;
        return Err(why);
    }
    record.worktree = Some(name);
    writes.store(record)?;
    Ok(path)
}

/// Give up the work of an operation that needs a commit which its base commit does not have, because the owner changed
/// the plan. The next session starts from the base branch as it is now (decision 0010). The branches of earlier attempts
/// stay in git. A worktree of the live phase, which a crash left, goes away. The operation frees its files, because
/// another one may need them first.
pub(crate) fn start_again(writes: &mut OwnWrites, record: &mut OpRecord) -> Result<(), String> {
    let of_live_phase = worktree_path(writes.repo(), record).display().to_string();
    if record.base.is_some() && record.worktree.as_ref().is_none_or(|w| *w == of_live_phase) {
        remove_worktree(writes.repo(), &record.operation, record.phase)?;
    }
    let entry = json!({
        "type": "start-again", "operation": record.operation, "phase": record.phase, "old_commit": record.last_commit,
        "time": now(),
    });
    writes.log(&entry)?;
    record.forget_work();
    writes.store(record)
}

/// Reserve the files of a reopened operation, so that nothing new takes them before its next session (decision 0010).
pub(crate) fn reserve(writes: &mut OwnWrites, record: &mut OpRecord, op: &Operation) -> Result<(), String> {
    record.held = Some(Files::of(op));
    record.held_since = Some(writes.log_length()?);
    writes.log(&json!({ "type": "reserve", "operation": op.id, "phase": record.phase, "time": now() }))?;
    writes.store(record)
}

/// Give up a reservation, because something before the operation is no longer finished. Else the two could wait for each
/// other (decision 0010).
pub(crate) fn give_up_reservation(writes: &mut OwnWrites, record: &mut OpRecord) -> Result<(), String> {
    let entry = json!({
        "type": "give-up-reservation", "operation": record.operation, "phase": record.phase, "time": now(),
    });
    writes.log(&entry)?;
    record.held = None;
    record.held_since = None;
    writes.store(record)
}

/// The gates of one commit. They run in their own thread, so sessions of other operations go on.
pub(crate) struct GateJob {
    repo: PathBuf,
    kind: String,
    commit: String,
    base: String,
    gates: Vec<GateFile>,
    /// A copy of the results of the controls. Only the thread of the driver writes `plan/`.
    controls: TempDir,
    timeout: Duration,
    mark: String,
    /// For a step of a unit: the id of the unit, and the commit that the step started from.
    step: Option<(String, String)>,
}

pub(crate) struct GatesRan {
    candidate: TempDir,
    /// The record of what the controls really gave. It is in memory, because code of the candidate can write any file.
    controls: Vec<u8>,
    run: KindRun,
    /// After an attack that passed: the gates of the kill step on the same commit. They judge every mutant so far, red team
    /// and mechanical, so they say whether the whole round had a survivor (duty T2 of the unit `unit_loop`).
    round: Option<KindRun>,
    /// The version line of each program that a gate of the run starts, by its name in the command.
    versions: BTreeMap<String, String>,
}

const ATTACK: &str = "unit-attack";
const WHOLE_ROUND: &str = "unit-kill";
/// What the last check of a unit runs. The attack is no part of it: it judges only new mutants.
pub(crate) const WHOLE_BRANCH: [&str; 4] = ["unit-spec", "unit-statements", "unit-kill", "unit-code"];

/// The commit that the work started from, for its gates. For a step of a unit, that is the start of the step.
pub(crate) const STEP_BASE: &str = "PDD_STEP_BASE";

const CONTROLS_COPY: &str = "controls.json";

impl GateJob {
    /// Run the gates of the kind in a clean clone of the commit, and then ask the programs of these gates for their versions.
    pub(crate) fn run(self) -> Result<GatesRan, String> {
        let candidate = clone_at(&self.repo, &self.commit)?;
        let controls = self.controls.path().join(CONTROLS_COPY);
        let env: Vec<(&str, &str)> = match &self.step {
            Some((unit, from)) => vec![(UNIT, unit.as_str()), (STEP_BASE, from.as_str())],
            None => vec![(STEP_BASE, self.base.as_str())],
        };
        let places = Places {
            candidate: candidate.path(),
            repo: &self.repo,
            commit: &self.base,
            record: &controls,
            timeout: self.timeout,
            mark: &self.mark,
            env: &env,
        };
        let run_all = |kind: &str| run_kind(&self.gates, kind, &places).map_err(|e| e.to_string());
        let mut run = run_all(if self.kind == CHECK { WHOLE_BRANCH[0] } else { &self.kind })?;
        if self.kind == CHECK {
            for kind in &WHOLE_BRANCH[1..] {
                let next = run_all(kind)?;
                run.runs.extend(next.runs);
                run.outputs.extend(next.outputs);
                if matches!(next.verdict, Verdict::Fail) {
                    run.verdict = next.verdict;
                }
            }
        }
        let whole = self.kind == ATTACK && !matches!(run.verdict, Verdict::Fail);
        let round = if whole { Some(run_all(WHOLE_ROUND)?) } else { None };
        // `run_kind` just wrote it. A program below can run code of the candidate when it is asked for its version.
        let controls = fs::read(&controls).map_err(|e| format!("cannot read the record of the control runs: {e}"))?;
        let ran = |g: &GateFile| {
            run.runs.iter().chain(round.iter().flat_map(|r| &r.runs)).any(|r| r.name == g.name.as_bytes())
        };
        let programs: Vec<&str> =
            self.gates.iter().filter(|g| ran(g)).filter_map(|g| g.command.first()).map(String::as_str).collect();
        let versions = program_versions(&programs, &self.repo, &self.commit, &self.base, &self.mark)?;
        Ok(GatesRan { candidate, controls, run, round, versions })
    }
}

/// Prepare the gates for the commit that `finish_session` checked.
pub(crate) fn begin_gates(
    writes: &mut OwnWrites,
    config: &Config,
    op: &Operation,
    record: &mut OpRecord,
    s: &Settings,
) -> Result<GateJob, String> {
    // A run that crashed after its review left these. They belong to that review, not to this run.
    record.findings.clear();
    record.no_reviewer = None;
    record.survivors = None;
    record.rejected.clear();
    let controls = TempDir::new("controls").map_err(|e| e.to_string())?;
    let job = GateJob {
        repo: writes.repo().to_path_buf(),
        kind: record.kind.clone(),
        commit: record.last_commit.clone().ok_or("Gating with no commit")?,
        base: match &op.step {
            Some(step) => step.start.clone(),
            None => record.base.clone().ok_or("Gating with no base commit")?,
        },
        step: op.step.as_ref().map(|step| (step.unit.id.clone(), step.from.clone())),
        gates: config.gates.clone(),
        controls,
        timeout: s.gate_timeout,
        mark: new_mark(record),
    };
    record.running = Some(job.mark.clone());
    writes.store(record)?;
    // Without a record, every control runs.
    let _ = fs::copy(writes.repo().join(CONTROLS), job.controls.path().join(CONTROLS_COPY));
    // The receipts that follow belong to this operation and phase (H3: the phase in each gate run).
    let entry = json!({
        "type": "gate-run", "operation": record.operation, "phase": record.phase, "kind": record.kind, "time": now(),
    });
    writes.log(&entry)?;
    Ok(job)
}

/// The statement and the mutant of a line `rejects: STATEMENT MUTANT`.
fn rejects(line: &str) -> Option<(String, String)> {
    let mut words = line.strip_prefix("rejects: ")?.split_whitespace().map(str::to_string);
    Some((words.next()?, words.next()?)).filter(|_| words.next().is_none())
}

/// Write one receipt for each gate, and return whether the gates pass. `changed` says what changed outside while they
/// ran: a gate that ran code which changed the driver's files proves nothing, whatever it says.
pub(crate) fn finish_gates(
    writes: &mut OwnWrites,
    config: &Config,
    record: &mut OpRecord,
    s: &Settings,
    ran: GatesRan,
    changed: Option<String>,
) -> Result<bool, String> {
    let GatesRan { candidate, controls, run, round, versions } = ran;
    let tampered = changed.is_some();
    let mut failed: Vec<String> = changed.into_iter().collect();
    let mut gates = Vec::new();
    if !tampered {
        // In a new folder, which no program of the run knows.
        let folder = TempDir::new("controls").map_err(|e| e.to_string())?;
        let copy = folder.path().join(CONTROLS_COPY);
        fs::write(&copy, &controls).map_err(|e| format!("cannot write the record of the control runs: {e}"))?;
        writes.controls(&copy)?;
    }
    let mut survivors = Vec::new();
    let own = run.runs.iter().zip(&run.outputs).map(|r| (false, r));
    for (of_the_round, (g, output)) in
        own.chain(round.iter().flat_map(|r| r.runs.iter().zip(&r.outputs)).map(|r| (true, r)))
    {
        let name = String::from_utf8_lossy(&g.name).into_owned();
        let file = config.gates.iter().find(|f| f.name == name).ok_or("a gate of the run has no file")?;
        // Which instructions produced the change: the hash of the agent file, and the version of the plugin that has it.
        let agent = record.agent.as_ref();
        let plugin = agent.and_then(|a| a.plugin.clone());
        let program = file.command.first().and_then(|p| versions.get(p)).cloned();
        let inputs = file.inputs.iter().filter_map(|i| input_sha256(&candidate.path().join(i)));
        writes.receipt(&Receipt {
            gate: name.clone(),
            input_hashes: inputs.chain(agent.map(|a| a.sha256.clone())).collect(),
            tool_versions: plugin.into_iter().chain(program).collect(),
            result: (&g.result).into(),
            time: now(),
            model: s.model.clone(),
        })?;
        if of_the_round && result_name(&g.result) == "fail" {
            // No fault of the red team: this is what its round found.
            survivors.push(output.clone());
        } else if of_the_round && result_name(&g.result) == "pass" {
            record.rejected.extend(output.lines().filter_map(rejects));
        } else if result_name(&g.result) != "pass" {
            failed.push(format!("{name}: {}\n{output}", result_name(&g.result)));
            gates.push(name.clone());
        }
        for (control, r) in file.negative_controls.iter().zip(&g.control_results) {
            if result_name(r) != "fail" {
                failed.push(format!(
                    "{name}: the gate is broken: its negative control {control} gives {}, not fail",
                    result_name(r)
                ));
            }
        }
    }
    // The verdict of the core on the step's own gates does not cover the round, whose gate can be broken too.
    let round_is_known = failed.is_empty() || round.is_none();
    let failures = run.runs.iter().filter(|g| result_name(&g.result) != "pass");
    record.fault_in_the_work = !tampered
        && !gates.is_empty()
        && failed.len() == gates.len()
        && failures.clone().all(|g| result_name(&g.result) == "fail");
    record.survivors = (!survivors.is_empty()).then(|| survivors.join("\n"));
    record.running = None;
    record.failure_log = if failed.is_empty() { None } else { Some(failed.join("\n")) };
    match &record.failure_log {
        None => record.gate_failures.clear(),
        // A run that something else changed says nothing about the work, and neither does a broken gate.
        Some(log) if !tampered && !gates.is_empty() => {
            record.gate_failures.push(GateFailure { gates, log: log.clone() });
        }
        Some(_) => {}
    }
    writes.store(record)?;
    Ok(!tampered && round_is_known && !matches!(run.verdict, Verdict::Fail))
}

/// `plan/lock`, held while a driver runs, so two drivers never step the same records. A crash leaves the file; the
/// owner removes it once no driver runs.
pub(crate) struct Lock(PathBuf);

fn lock_path(repo: &Path) -> PathBuf {
    repo.join("plan").join("lock")
}

impl Lock {
    pub(crate) fn take(repo: &Path) -> Result<Lock, String> {
        let path = lock_path(repo);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => Ok(Lock(path)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!(
                "{} exists: another driver runs, or one crashed; remove the file once no driver runs",
                path.display()
            )),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Stop when the log does not verify: someone changed it.
pub(crate) fn check_log(repo: &Path) -> Result<(), String> {
    let log = log_path(repo);
    if !log.exists() {
        return Ok(());
    }
    match verify_log(&log) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!("{}: the hash chain does not verify; the log was changed", log.display())),
        Err(p) => Err(format!("{}: {}", p.file, p.reason)),
    }
}

/// Stop when the record does not match the log: someone changed it. Each step writes the log first and the record after
/// it, so the record matches the last step of the operation in the log, or, after a crash between the two writes, the
/// step before it. A step that such a crash made the driver repeat counts once.
pub(crate) fn check_record(repo: &Path, record: &OpRecord) -> Result<(), String> {
    let log = log_path(repo);
    let mut steps = vec![("Planned".to_string(), 0)];
    if log.exists() {
        for e in log_contents(&log).map_err(|p| format!("{}: {}", p.file, p.reason))? {
            let ours = e["type"] == "event" && e["operation"] == record.operation.as_str() && e["outcome"] == "stepped";
            if ours {
                steps.push((e["state"].as_str().unwrap_or_default().into(), e["phase"].as_u64().unwrap_or_default()));
            }
        }
    }
    steps.dedup();
    let now = (record.state.clone(), u64::from(record.phase));
    if steps.iter().rev().take(2).any(|s| *s == now) {
        return Ok(());
    }
    Err(format!(
        "the record of '{}' says {} in phase {}, but the log does not",
        record.operation, record.state, record.phase
    ))
}

/// How `pdd answer` ended.
#[derive(Debug, PartialEq, Eq)]
pub enum AnswerEnd {
    /// The answer settles the block: the operation is Ready, and the next `pdd run` starts a session with the answer.
    /// `ignored` names each decision for a finding that the block does not have (decision 0009).
    Applied { ignored: Vec<u32> },
    /// A driver runs, and it takes the answer soon.
    Left,
    /// The answer does not settle the block, for the reasons given. Nothing changed, so the block keeps its number.
    NotValid(Vec<String>),
    /// The answer is for an older block. The core dropped it, and nothing changed.
    Old,
}

/// Hand the owner's answer to the blocked operation that it names (proposal 0010, part 5). While a driver runs, leave the
/// answer for it (proposal 0014, section 7): only that driver may write the records.
pub fn answer_operation(repo: &Path, owner: &OwnerRules, answer: &Answer) -> Result<AnswerEnd, String> {
    if !valid_operation(&answer.operation) {
        return Err(format!("the operation id '{}' must be letters, digits, '-', '_' and '.' only", answer.operation));
    }
    let lock = Lock::take(repo);
    if lock.is_ok() {
        check_log(repo)?;
    } else if !lock_path(repo).exists() {
        // The run ended just now, or `plan/` is not there.
        return Err(lock.err().unwrap_or_default());
    }
    let mut record = load_record(repo, &answer.operation)?
        .ok_or_else(|| format!("the operation '{}' has no record: it never ran", answer.operation))?;
    if lock.is_ok() {
        check_record(repo, &record)?;
        return apply_answer(&mut OwnWrites::open(repo)?, &mut record, owner, answer);
    }
    // The run checks all of this again. Here it tells the owner about a mistake at once.
    if let Some(end) = refused(repo, &record, owner, answer)? {
        return Ok(end);
    }
    leave_answer(repo, answer)?;
    Ok(AnswerEnd::Left)
}

/// Why this answer changes nothing, or `None` when it settles the open block. The core decides that.
fn refused(repo: &Path, record: &OpRecord, owner: &OwnerRules, answer: &Answer) -> Result<Option<AnswerEnd>, String> {
    if record.state != "Blocked" {
        return Err(format!("the operation '{}' is {}, not Blocked", record.operation, record.state));
    }
    if answer.block > record.phase {
        return Err(format!("the open block of '{}' is {}, not {}", record.operation, record.phase, answer.block));
    }
    if answer.block < record.phase {
        return Ok(Some(AnswerEnd::Old));
    }
    let numbers = record.findings.iter().map(|f| f.number).collect();
    let valid = settles(record.phase, numbers, answer, owner)?;
    if !valid {
        return Ok(Some(AnswerEnd::NotValid(mistakes(&record.findings, answer, owner))));
    }
    // A wrong name in the file of the new task would stop every later run.
    let after: Vec<String> = answer
        .findings
        .iter()
        .flat_map(|d| match d {
            Decision::Deferred { after, .. } => after.clone(),
            _ => vec![],
        })
        .collect();
    if after.is_empty() {
        return Ok(None);
    }
    if record.unit.is_some() {
        return Ok(Some(AnswerEnd::NotValid(vec![
            "a problem of a unit cannot wait for a task yet: leave `after` out".into(),
        ])));
    }
    let plan = read_plan(repo)?;
    let known = |name: &str| {
        let is_cancelled = || load_record(repo, name).is_ok_and(|r| r.is_some_and(|r| r.state == "Cancelled"));
        plan.get(name).map(|_| !is_cancelled())
    };
    let wrong = wrong_after(&record.operation, &after, known);
    Ok((!wrong.is_empty()).then_some(AnswerEnd::NotValid(wrong)))
}

/// Give the answer to the core. The driver asks whether it settles the block before the state machine gets the event, so a
/// mistake in the file never makes a new block. The event carries the block number of the file, not the live phase, so the
/// core drops an old answer.
pub(crate) fn apply_answer(
    writes: &mut OwnWrites,
    record: &mut OpRecord,
    owner: &OwnerRules,
    answer: &Answer,
) -> Result<AnswerEnd, String> {
    let ignored = unknown_findings(&record.findings, answer);
    let valid = match refused(writes.repo(), record, owner, answer)? {
        Some(AnswerEnd::Old) => false,
        Some(end) => return Ok(end),
        None => true,
    };
    if valid {
        let decided = decisions(&record.findings, answer);
        // The log keeps the decisions, because the next answer replaces them in the record. The log first: a crash after
        // it leaves the operation Blocked, and the owner gives the answer again.
        let entry = json!({
            "type": "answer", "operation": record.operation, "phase": record.phase, "text": answer.text,
            "decisions": answer.findings, "time": now(),
        });
        writes.log(&entry)?;
        record.answer = Some([vec![answer.text.clone()], decided.clone()].concat().join("\n"));
        if record.unit.is_some() {
            let is_accepted = |f: &&Finding| {
                answer.findings.iter().any(|d| matches!(d, Decision::Accepted { number } if *number == f.number))
            };
            record.accepted = record.findings.iter().filter(is_accepted).map(|f| f.text.clone()).collect();
        }
        record.decided.extend(decided);
        for d in answer.findings.iter().filter(|_| record.unit.is_none()) {
            let Decision::Deferred { number, reason, due, after } = d else { continue };
            let Some(finding) = record.findings.iter().find(|f| f.number == *number) else { continue };
            let id = new_id(writes.repo(), &record.operation, &record.postponed)?;
            let (finding, reason) = (finding.text.clone(), reason.clone());
            record.postponed.push(Postponed { id, finding, reason, due: due.clone(), after: after.clone() });
        }
        record.findings.clear();
        // Also this answer of the owner lets pdd repair the plan once more (duty G9).
        record.repaired = 0;
    }
    let facts = Facts { repair_valid: valid, ..NO_FACTS };
    match deliver(writes, record, answer.block, Event::AnswerOrRepairApplied, facts)? {
        Stepped::Moved(_) if record.state == "Ready" => Ok(AnswerEnd::Applied { ignored }),
        Stepped::Moved(_) => Err(format!("the answer moved the operation to {}, not Ready", record.state)),
        Stepped::Dropped => Ok(AnswerEnd::Old),
        Stepped::Refused(_) => Err("the core refused the answer".into()),
    }
}

/// Where `pdd answer` leaves an answer for the driver that runs: one file for each operation, so a new answer replaces one
/// that the driver did not take yet.
pub(crate) const LEFT_ANSWERS: &str = "plan/answers";

/// Whether an answer to this operation waits for the run to take it.
pub(crate) fn left_answer(repo: &Path, operation: &str) -> bool {
    repo.join(LEFT_ANSWERS).join(format!("{operation}.json")).exists()
}

fn leave_answer(repo: &Path, answer: &Answer) -> Result<(), String> {
    let dir = repo.join(LEFT_ANSWERS);
    let (part, path) = (dir.join(format!("{}.part", answer.operation)), dir.join(format!("{}.json", answer.operation)));
    let text = serde_json::to_vec_pretty(answer).map_err(|e| e.to_string())?;
    // The driver reads only whole files.
    fs::create_dir_all(&dir)
        .and_then(|()| fs::write(&part, text))
        .and_then(|()| fs::rename(&part, &path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Take each answer that `pdd answer` left, and say in plain words what became of it. An answer that does not fit goes too:
/// the block stays open, and the owner answers again.
pub(crate) fn take_left_answers(
    writes: &mut OwnWrites,
    records: &mut BTreeMap<String, OpRecord>,
    owner: impl Fn() -> OwnerRules,
) -> Result<Vec<TakenAnswer>, String> {
    let mut taken = Vec::new();
    let Ok(entries) = fs::read_dir(writes.repo().join(LEFT_ANSWERS)) else { return Ok(taken) };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|x| x == "json"));
    files.sort();
    for path in files {
        let operation = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let text = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let answer: Option<Answer> = serde_json::from_slice(&text).ok().filter(|a: &Answer| a.operation == operation);
        let end = match (&answer, records.get_mut(&operation)) {
            // For example, the operation is not Blocked any more. That must not stop the run.
            (Some(answer), Some(record)) => {
                apply_answer(writes, record, &owner(), answer).unwrap_or_else(|why| AnswerEnd::NotValid(vec![why]))
            }
            _ => AnswerEnd::NotValid(vec!["it is no answer to an operation that ran".into()]),
        };
        let not_taken = match end {
            AnswerEnd::Applied { .. } => None,
            AnswerEnd::NotValid(why) => Some(why.join("; ")),
            AnswerEnd::Old | AnswerEnd::Left => Some("it is for an older block".into()),
        };
        if let Some(why) = &not_taken {
            writes.log(&json!({ "type": "answer-not-taken", "operation": operation, "why": why, "time": now() }))?;
        }
        // After the step: a crash before this leaves an answer to an older block, which the next run drops.
        fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        taken.push(TakenAnswer { operation, text: answer.map(|a| a.text).unwrap_or_default(), not_taken });
    }
    Ok(taken)
}

/// An answer that a run took from `plan/answers/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TakenAnswer {
    pub operation: String,
    pub text: String,
    /// Why it changed nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_taken: Option<String>,
}
