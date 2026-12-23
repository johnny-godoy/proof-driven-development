//! The operation loop: one operation from Planned to Done or to a block, with the verified core taking every decision
//! (proposal 0009, the first slice, steps 2 to 5; decision 0008).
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
//! What this slice does not do yet, and why:
//! - No scheduler and no predecessors: the driver tags "A predecessor finishes" and "The schedule assigns a slot"
//!   itself, with the facts "All predecessors Done" and "The position has free capacity" true, because the run has
//!   one operation.
//! - No orchestrator: a block writes the event to `plan/pending.jsonl` for the owner and stops the driver.
//! - No push and no CI: "Push the branch, start CI and the reviewer" runs the gates of the kind on the committed
//!   worktree, and then a reviewer session (`review.rs`). Done means that the gates passed and the reviewer has no
//!   finding, or that no reviewer started (decision 0009), and then the driver says so. The driver never merges: the owner's merge lands the branch.
//! - No read isolation: the session's worktree sits inside the repository, and nothing stops a session from writing
//!   outside it. The driver detects it instead: it hashes `plan/`, the main checkout's commit and `git status`,
//!   and the shared git configuration and hooks before and after the session, and a change makes the result invalid, which blocks. A sandbox comes in a later slice.
//! - A session that outlives a crash of the driver is not killed on restart; the new session gets a new result file
//!   name, so the old one's result never counts. The receipt's `model` is the worker command and `tool_versions` is
//!   empty until the driver can ask the tools.

use crate::answer::{decisions, mistakes, settles, unknown_findings, Answer, OwnerRules};
use crate::changes::{allowed_outputs, forbidden_changes};
use crate::config::{read_operation, Config, Operation, Problem};
use crate::gates::{clone_at, file_sha256, input_sha256, result_name, run_kind, Places};
use crate::git::{entry_type, git, git_bytes, git_line};
use crate::receipts::{append_record, log_contents, verify_log, write_receipt, Receipt};
use crate::review::run_reviewer;
use crate::start::check;
use crate::worker::{create_worktree, event_of, remove_worktree, run_worker, write_brief, Brief, WorkerEnd};
use pdd_core::events::filter::filtered_step;
use pdd_core::events::spec::{FilteredStep, Filter, Refusal, Tag};
use pdd_core::facts::decide::every_finding_disposed;
use pdd_core::gate_plan::spec::Verdict;
use pdd_core::machine::spec::{Action, Event, Facts, Op, OpState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    /// The owner's last answer, as the next session reads it.
    #[serde(default)]
    pub answer: Option<String>,
    /// Each finding that the owner decided, with the decision, for the next reviewer.
    #[serde(default)]
    pub decided: Vec<String>,
    /// The block the owner must answer, set by the step that routes it, so a restart can write the pending entry
    /// again.
    pub pending: Option<Pending>,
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
    /// The operation was cancelled.
    Cancelled,
    /// The driver stopped without a move of the machine, for the reason given.
    Stopped(String),
}

/// Where the results of the gate controls stay between runs, so a control runs again only when something changed.
const CONTROLS: &str = "plan/controls.json";

/// What the loop needs besides the configuration.
pub struct Settings {
    /// The command that starts a worker session; the prompt is added as its last argument.
    pub worker_command: Vec<String>,
    pub worker_timeout: Duration,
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

fn state_of(name: &str) -> Option<OpState> {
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

fn event_name(e: &Event) -> &'static str {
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

/// The facts that hold for every event of this slice. Each source sets the one that its own row reads; the others stay
/// false.
const FACTS: Facts = Facts {
    all_predecessors_done: true,
    free_capacity: true,
    schema_valid: false,
    every_finding_disposed: false,
    repair_valid: false,
};

/// Whether an operation id is safe in a file name and a branch name.
fn valid_operation(op: &str) -> bool {
    !op.is_empty()
        && !op.starts_with('.')
        && !op.starts_with('-')
        && op.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !op.contains("..")
}

fn record_path(repo: &Path, operation: &str) -> PathBuf {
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
pub fn deliver(repo: &Path, record: &mut OpRecord, tag_phase: u32, ev: Event, f: Facts) -> Result<Stepped, String> {
    let state = state_of(&record.state).ok_or_else(|| format!("the record names an unknown state '{}'", record.state))?;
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
    append_record(&log_path(repo), &entry).map_err(|p| format!("{}: {}", p.file, p.reason))?;
    if let Stepped::Moved(_) = stepped {
        store_record(repo, &next)?;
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
        "TimeoutOrBudgetSpent" => format!("The session ran past its timeout. Its worktree is kept.\n{log}").trim_end().into(),
        "ResultFileWritten" if !log.is_empty() => log,
        "ResultFileWritten" => "The session left no valid result file.".into(),
        other => format!("The event {other} blocked the operation."),
    }
}

/// Add the block of `record` to `plan/pending.jsonl`, unless an entry for the same operation and phase is there.
/// Safe to do twice, so a restart writes it when a crash came between the step and this write.
fn write_pending(repo: &Path, record: &OpRecord) -> Result<(), String> {
    use std::io::Write;
    let Some(p) = &record.pending else { return Ok(()) };
    let path = repo.join("plan").join("pending.jsonl");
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
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(file, "{line}").map_err(|e| format!("{}: {e}", path.display()))
}

/// What a session or a gate could change outside its own directory: for each name, a hash or a text. It holds every file
/// under `plan/`, the main checkout's commit and `git status`, and what every worktree shares with the main checkout: the
/// git configuration, attributes, hooks and replacement refs. The driver writes none of them while a session runs. Other
/// branches are not here, because the owner may work on them at the same time.
pub(crate) fn outside_state(repo: &Path) -> Result<BTreeMap<String, String>, String> {
    let git_dir = repo.join(git_line(repo, &["rev-parse", "--git-common-dir"])?);
    let mut dirs = vec![repo.join("plan"), git_dir.join("hooks"), git_dir.join("info")];
    let mut seen = BTreeMap::new();
    seen.insert("the git configuration".into(), file_sha256(&git_dir.join("config")).unwrap_or_default());
    seen.insert("the commit of the main checkout".into(), git_line(repo, &["rev-parse", "HEAD"])?);
    let refs = git_bytes(repo, &["for-each-ref", "refs/replace/"])?;
    seen.insert("the replacement refs".into(), String::from_utf8_lossy(&refs).into_owned());
    let status = git_bytes(repo, &["status", "--porcelain=v1", "--untracked-files=all"])?;
    seen.insert("git status of the main checkout".into(), String::from_utf8_lossy(&status).into_owned());
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let name = path.strip_prefix(repo).unwrap_or(&path).display().to_string();
                seen.insert(name, file_sha256(&path).unwrap_or_default());
            }
        }
    }
    Ok(seen)
}

/// When something outside changed since `before`: say what, and forget the results of the gate controls, which may be
/// forged. The driver runs the controls again.
pub(crate) fn outside_change(repo: &Path, before: &BTreeMap<String, String>) -> Result<Option<String>, String> {
    let after = outside_state(repo)?;
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).filter(|k| before.get(*k) != after.get(*k)).collect();
    if names.is_empty() {
        return Ok(None);
    }
    let _ = fs::remove_file(repo.join(CONTROLS));
    let names: Vec<&str> = names.into_iter().map(String::as_str).collect();
    Ok(Some(format!("something outside the session's directory changed while it ran: {}", names.join(", "))))
}

/// Commit what the worktree holds on its branch, so the gates run on a commit and the branch exists for the owner.
/// The brief and the result files are left out. Nothing to commit is no error. Returns the commit.
fn commit_worktree(worktree: &Path, operation: &str, phase: u32) -> Result<String, String> {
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
    let add = git(&["add", "-A", "--", ".", ":(exclude).pdd/brief.json", ":(exclude).pdd/result-*"])?;
    if !add.status.success() {
        return Err(format!("git add: {}", String::from_utf8_lossy(&add.stderr)));
    }
    if !git(&["diff", "--cached", "--quiet"])?.status.success() {
        let msg = format!("pdd: {operation}, phase {phase}");
        let commit = git(&["commit", "-q", "--no-verify", "-m", &msg])?;
        if !commit.status.success() {
            return Err(format!("git commit: {}", String::from_utf8_lossy(&commit.stderr)));
        }
    }
    git_line(worktree, &["rev-parse", "--verify", "HEAD^{commit}"])
}

/// Run the worker session of the live phase, commit its work, and return its event and facts, tagged with the phase the
/// session started in. A result counts only when the operation allows each changed path.
fn run_session(repo: &Path, op: &Operation, record: &mut OpRecord, s: &Settings) -> Result<(u32, Event, Facts), String> {
    let phase = record.phase;
    let worktree = start_worktree(repo, record)?;
    let brief = Brief {
        operation: record.operation.clone(),
        kind: record.kind.clone(),
        phase,
        position: op.position.clone(),
        agent_file: format!(".claude/agents/{}.md", op.position),
        task: op.task.clone(),
        inputs: op.inputs.clone(),
        outputs: op.outputs.clone(),
        // A new name on every start, so the result of a session that outlived a crash never counts.
        result_file: format!(".pdd/result-{phase}-{}.json", nonce()),
        result_schema: ".pdd/schemas/result.schema.json".into(),
        budget_seconds: s.worker_timeout.as_secs(),
        failure_log: record.failure_log.clone(),
        answer: record.answer.clone(),
        change: None,
        decided: record.decided.clone(),
    };
    let brief_path = write_brief(&worktree, &brief).map_err(|ps| {
        ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; ")
    })?;
    let before = outside_state(repo)?;
    let end = run_worker(&s.worker_command, &worktree, &brief_path, &brief, s.worker_timeout);
    let (ev, schema_valid) = event_of(&end);
    let base = record.base.clone().ok_or("a session with no base commit")?;
    let outputs = allowed_outputs(repo, &base, &op.outputs)?;
    let mut invalid = Vec::new();
    // The session wrote the driver's state or the main checkout: its result does not count.
    invalid.extend(outside_change(repo, &before)?);
    let commit = commit_worktree(&worktree, &record.operation, phase)?;
    invalid.extend(forbidden_changes(repo, &base, &commit, &outputs)?);
    record.last_commit = Some(commit);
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
        store_record(repo, record)?;
        return Ok((phase, ev, Facts { schema_valid, ..FACTS }));
    }
    record.failure_log = Some(invalid.join("\n"));
    store_record(repo, record)?;
    // A timeout blocks by itself. Any other end of a session that broke a rule is an invalid result.
    let ev = if matches!(ev, Event::TimeoutOrBudgetSpent) { ev } else { Event::ResultFileWritten };
    Ok((phase, ev, FACTS))
}

/// The worktree of the live phase. A restart in Running finds the one that the crash left and uses it again (H4).
///
/// The record names the worktree only after git made it, so a crash halfway leaves a record with a base and no worktree.
/// The next start then removes the half-made one, whose missing files would else count as deletes.
fn start_worktree(repo: &Path, record: &mut OpRecord) -> Result<PathBuf, String> {
    let path = repo.join(".pdd").join("work").join(format!("{}-{}", record.operation, record.phase));
    let name = path.display().to_string();
    if record.worktree.as_deref() == Some(name.as_str()) {
        if !path.is_dir() {
            return Err(format!("the worktree {name} of the live phase is gone"));
        }
        return Ok(path);
    }
    if record.worktree.is_none() && record.base.is_some() {
        remove_worktree(repo, &record.operation, record.phase)?;
    }
    let old = record.clone();
    let head = git_line(repo, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    let start = record.last_commit.clone().unwrap_or_else(|| head.clone());
    record.base.get_or_insert(head);
    record.worktree = None;
    store_record(repo, record)?;
    if let Err(why) = create_worktree(repo, &record.operation, record.phase, &start) {
        // The path or the branch is not ours, for example of an operation with the same id whose record was removed. Put
        // the old record back, so the next start does not remove it.
        *record = old;
        store_record(repo, record)?;
        return Err(why);
    }
    record.worktree = Some(name);
    store_record(repo, record)?;
    Ok(path)
}

/// Run the gates of the kind in a clean clone of the commit that `run_session` checked, and write one receipt per gate.
/// When they pass, run the reviewer on the same commit. Return the event and its facts, tagged with the phase the gates
/// started in.
fn run_gates(
    repo: &Path,
    config: &Config,
    op: &Operation,
    record: &mut OpRecord,
    s: &Settings,
) -> Result<(u32, Event, Facts), String> {
    let phase = record.phase;
    let commit = record.last_commit.clone().ok_or("Gating with no commit")?;
    // A run that crashed after its review left these. They belong to that review, not to this run.
    record.findings.clear();
    record.no_reviewer = None;
    let candidate = clone_at(repo, &commit)?;
    let candidate = candidate.path();
    // The receipts that follow belong to this operation and phase (H3: the phase in each gate run).
    let entry = json!({ "type": "gate-run", "operation": record.operation, "phase": phase, "kind": record.kind, "time": now() });
    append_record(&log_path(repo), &entry).map_err(|p| format!("{}: {}", p.file, p.reason))?;
    let places = Places {
        candidate,
        repo,
        commit: record.base.as_deref().ok_or("Gating with no base commit")?,
        record: &repo.join(CONTROLS),
        timeout: s.gate_timeout,
    };
    let mut before = outside_state(repo)?;
    let run = run_kind(&config.gates, &record.kind, &places).map_err(|e| e.to_string())?;
    // `run_kind` itself writes the results of the controls, as its last step.
    let controls = file_sha256(&repo.join(CONTROLS)).unwrap_or_default();
    before.insert(CONTROLS.into(), controls);
    let mut failed: Vec<String> = outside_change(repo, &before)?.into_iter().collect();
    let tampered = !failed.is_empty();
    for (g, output) in run.runs.iter().zip(&run.outputs) {
        let name = String::from_utf8_lossy(&g.name).into_owned();
        let file = config.gates.iter().find(|f| f.name == name).ok_or("a gate of the run has no file")?;
        let input_hashes = file.inputs.iter().filter_map(|i| input_sha256(&candidate.join(i))).collect();
        let receipt = Receipt {
            gate: name.clone(),
            input_hashes,
            tool_versions: vec![],
            result: (&g.result).into(),
            time: now(),
            model: s.model.clone(),
        };
        write_receipt(&log_path(repo), &receipt)
            .map_err(|ps| ps.iter().map(|p| p.reason.clone()).collect::<Vec<_>>().join("; "))?;
        if result_name(&g.result) != "pass" {
            failed.push(format!("{name}: {}\n{output}", result_name(&g.result)));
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
    record.failure_log = if failed.is_empty() { None } else { Some(failed.join("\n")) };
    store_record(repo, record)?;
    // A gate that ran code which changed the driver's files proves nothing, whatever it says.
    if tampered || matches!(run.verdict, Verdict::Fail) {
        return Ok((phase, Event::GateFails, FACTS));
    }
    let end = run_reviewer(repo, op, record, &commit, s)?;
    let every_finding_disposed = every_finding_disposed(&end, record.phase);
    Ok((phase, Event::AllGatesPass, Facts { every_finding_disposed, ..FACTS }))
}

/// Read `plan/operations/<id>.toml` from the commit `HEAD` of the main checkout. The working tree does not count, so a
/// session cannot write its own task: a task becomes real only when someone commits it on the base branch.
fn committed_operation(repo: &Path, id: &str) -> Result<Operation, String> {
    let path = format!("plan/operations/{id}.toml");
    if entry_type(repo, "HEAD", &path)?.is_none() {
        return Err(format!("{path} is not in the commit HEAD: write the operation file and commit it"));
    }
    let text = git_bytes(repo, &["show", &format!("HEAD:{path}")])?;
    read_operation(Path::new(&path), &String::from_utf8_lossy(&text))
        .map_err(|ps| ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "))
}

/// `plan/lock`, held while a driver runs, so two drivers never step the same records. A crash leaves the file; the
/// owner removes it once no driver runs.
struct Lock(PathBuf);

impl Lock {
    fn take(repo: &Path) -> Result<Lock, String> {
        let path = repo.join("plan").join("lock");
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
fn check_log(repo: &Path) -> Result<(), String> {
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
/// step before it.
fn check_record(repo: &Path, record: &OpRecord) -> Result<(), String> {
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
    let now = (record.state.clone(), u64::from(record.phase));
    if steps.iter().rev().take(2).any(|s| *s == now) {
        return Ok(());
    }
    Err(format!("the record of '{}' says {} in phase {}, but the log does not", record.operation, record.state, record.phase))
}

/// How `pdd answer` ended.
#[derive(Debug, PartialEq, Eq)]
pub enum AnswerEnd {
    /// The answer settles the block: the operation is Ready, and the next `pdd run` starts a session with the answer.
    /// `ignored` names each decision for a finding that the block does not have (decision 0009).
    Applied { ignored: Vec<u32> },
    /// The answer does not settle the block, for the reasons given. Nothing changed, so the block keeps its number.
    NotValid(Vec<String>),
    /// The answer is for an older block. The core dropped it, and nothing changed.
    Old,
}

/// Hand the owner's answer to the blocked operation that it names (proposal 0010, part 5). The core decides whether it
/// settles the block. The driver asks it before the state machine gets the event, so a mistake in the file never makes
/// a new block. The event carries the block number of the file, not the live phase, so an old answer is dropped.
pub fn answer_operation(repo: &Path, owner: &OwnerRules, answer: &Answer) -> Result<AnswerEnd, String> {
    if !valid_operation(&answer.operation) {
        return Err(format!("the operation id '{}' must be letters, digits, '-', '_' and '.' only", answer.operation));
    }
    let _lock = Lock::take(repo)?;
    check_log(repo)?;
    let mut record = load_record(repo, &answer.operation)?
        .ok_or_else(|| format!("the operation '{}' has no record: it never ran", answer.operation))?;
    check_record(repo, &record)?;
    if record.state != "Blocked" {
        return Err(format!("the operation '{}' is {}, not Blocked", record.operation, record.state));
    }
    if answer.block > record.phase {
        return Err(format!("the open block of '{}' is {}, not {}", record.operation, record.phase, answer.block));
    }
    let ignored = unknown_findings(&record.findings, answer);
    let numbers = record.findings.iter().map(|f| f.number).collect();
    let valid = settles(record.phase, numbers, answer, owner)?;
    if answer.block == record.phase {
        if !valid {
            return Ok(AnswerEnd::NotValid(mistakes(&record.findings, answer, owner)));
        }
        let decided = decisions(&record.findings, answer);
        // The log keeps the decisions, because the next answer replaces them in the record. The log first: a crash after
        // it leaves the operation Blocked, and the owner gives the answer again.
        let entry = json!({
            "type": "answer", "operation": record.operation, "phase": record.phase, "text": answer.text,
            "decisions": answer.findings, "time": now(),
        });
        append_record(&log_path(repo), &entry).map_err(|p| format!("{}: {}", p.file, p.reason))?;
        record.answer = Some([vec![answer.text.clone()], decided.clone()].concat().join("\n"));
        record.decided.extend(decided);
        record.findings.clear();
    }
    let facts = Facts { repair_valid: valid, ..FACTS };
    match deliver(repo, &mut record, answer.block, Event::AnswerOrRepairApplied, facts)? {
        Stepped::Moved(_) if record.state == "Ready" => Ok(AnswerEnd::Applied { ignored }),
        Stepped::Moved(_) => Err(format!("the answer moved the operation to {}, not Ready", record.state)),
        Stepped::Dropped => Ok(AnswerEnd::Old),
        Stepped::Refused(_) => Err("the core refused the answer".into()),
    }
}

/// Run `operation`, which its committed operation file describes, until it is Done, Blocked or Cancelled, or the driver must stop. A stored record is
/// picked up where it stopped.
pub fn run_operation(repo: &Path, config: &Config, operation: &str, s: &Settings) -> Result<RunEnd, String> {
    if !valid_operation(operation) {
        return Err(format!("the operation id '{operation}' must be letters, digits, '-', '_' and '.' only"));
    }
    // The session and the gates run in other directories, so every path that they get must be absolute.
    let repo = &fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let op = committed_operation(repo, operation)?;
    let kind = op.kind.as_str();
    fs::create_dir_all(repo.join("plan")).map_err(|e| e.to_string())?;
    let _lock = Lock::take(repo)?;
    check_log(repo)?;
    let stored = load_record(repo, operation)?;
    let base = stored.as_ref().and_then(|r| r.base.clone()).unwrap_or_else(|| "HEAD".into());
    allowed_outputs(repo, &base, &op.outputs)?;
    if let Some(r) = &stored {
        check_record(repo, r)?;
        if r.kind != kind {
            return Err(format!("the operation '{operation}' is of the kind '{}'", r.kind));
        }
    }
    let plans = check(config).map_err(|ps: Vec<Problem>| {
        ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; ")
    })?;
    let kind_plan =
        plans.iter().find(|p| p.kind == kind).ok_or_else(|| format!("no gate or budget names the kind '{kind}'"))?;
    let retries = u8::try_from(kind_plan.retries)
        .map_err(|_| format!("the retry budget of '{kind}' is {}, more than the machine's 255", kind_plan.retries))?;
    let mut record = match stored {
        Some(r) => r,
        None => {
            let r = OpRecord {
                operation: operation.into(),
                kind: kind.into(),
                state: "Planned".into(),
                retries_left: retries,
                blocks: 0,
                phase: 0,
                failure_log: None,
                worktree: None,
                base: None,
                last_commit: None,
                findings: vec![],
                no_reviewer: None,
                answer: None,
                decided: vec![],
                pending: None,
            };
            store_record(repo, &r)?;
            r
        }
    };
    loop {
        // The next event: from the state, since the driver itself is the only source in this slice. Events with no
        // source take the live phase; a session's or a gate run's event takes the phase it started in.
        let (tag, ev, f) = match record.state.as_str() {
            "Planned" => (record.phase, Event::PredecessorFinished, FACTS),
            "Ready" => (record.phase, Event::SlotAssigned, FACTS),
            "Running" => run_session(repo, &op, &mut record, s)?,
            "Gating" => run_gates(repo, config, &op, &mut record, s)?,
            "Blocked" => {
                // A crash may have come between the step and the pending entry: write it if it is missing.
                write_pending(repo, &record)?;
                return Ok(RunEnd::Blocked { phase: record.phase });
            }
            "Done" => return Ok(RunEnd::Done { commit: record.last_commit.clone(), no_reviewer: record.no_reviewer.clone() }),
            "Cancelled" => return Ok(RunEnd::Cancelled),
            other => return Err(format!("the record names an unknown state '{other}'")),
        };
        let name = event_name(&ev);
        match deliver(repo, &mut record, tag, ev, f)? {
            Stepped::Dropped => return Ok(RunEnd::Stopped(format!("the core dropped '{name}' of phase {tag}"))),
            Stepped::Refused(r) => {
                let why = match r {
                    Refusal::PhaseNeverGiven => "the phase was never given",
                    Refusal::NoNextPhaseNumber => "no next phase number",
                };
                return Ok(RunEnd::Stopped(format!("the core refused '{name}': {why}")));
            }
            Stepped::Moved(action) => match action {
                Action::RouteEvent { .. }
                | Action::StopSessionKeepWorktreeAndRoute { .. }
                | Action::RouteEventAndAskForSplit { .. } => {
                    write_pending(repo, &record)?;
                    return Ok(RunEnd::Blocked { phase: record.phase });
                }
                Action::Rejected => {
                    return Ok(RunEnd::Stopped(format!("the machine ignored '{name}' in {}", record.state)))
                }
                // The next turn of the loop does what the new state asks: start a session, run the gates, or end.
                _ => {}
            },
        }
    }
}
