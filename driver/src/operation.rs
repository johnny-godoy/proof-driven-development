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
//! - No push, no CI and no reviewer: "Push the branch, start CI and the reviewer" commits the worktree on its branch
//!   and runs the gates of the kind on it, as the first slice says (step 3). No reviewer ran, so the fact "Every
//!   review finding has a disposition" is false (review finding H1). When the gates pass, the core makes that an
//!   error: the operation blocks, and the pending entry asks the owner to review the branch and merge it. The driver
//!   never merges in this slice.
//! - No read isolation: the session's worktree sits inside the repository, and nothing stops a session from writing
//!   outside it. The driver detects it instead: it hashes `plan/`, the main checkout's commit and `git status`,
//!   and the shared git configuration and hooks before and after the session, and a change makes the result invalid, which blocks. A sandbox comes in a later slice.
//! - A session that outlives a crash of the driver is not killed on restart; the new session gets a new result file
//!   name, so the old one's result never counts. The receipt's `model` is the worker command and `tool_versions` is
//!   empty until the driver can ask the tools.

use crate::config::{read_operation, Config, Operation, Problem};
use crate::gates::{file_sha256, input_sha256, result_name, run_kind, Places};
use crate::receipts::{append_record, write_receipt, Receipt};
use crate::start::check;
use crate::receipts::verify_log;
use crate::worker::{create_worktree, event_of, run_worker, write_brief, Brief, WorkerEnd};
use pdd_core::events::filter::filtered_step;
use pdd_core::events::spec::{FilteredStep, Filter, Refusal, Tag};
use pdd_core::gate_plan::spec::Verdict;
use pdd_core::machine::spec::{Action, Event, Facts, Op, OpState};
use serde::{Deserialize, Serialize};
use serde_json::json;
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
    /// The worktree of the live session, once one started.
    pub worktree: Option<String>,
    /// The commit that the live session started from. The gates and their controls come from it, not from the
    /// session's branch (proposal 0010, part 2). A hash names one content, so no session can change what it holds.
    pub base: Option<String>,
    /// The block the owner must answer, set by the step that routes it, so a restart can write the pending entry
    /// again.
    pub pending: Option<Pending>,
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
    /// The operation is Done. Not reached in this slice: with no reviewer, passing gates block for the owner.
    Done { worktree: Option<String> },
    /// The operation is Blocked; the event is in `plan/pending.jsonl`.
    Blocked { phase: u32 },
    /// The operation was cancelled.
    Cancelled,
    /// The driver stopped without a move of the machine, for the reason given.
    Stopped(String),
}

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

/// The facts of one event in this slice. Only the guard of the event's own row matters to the machine. No reviewer
/// runs in this slice, so "Every review finding has a disposition" is false (review finding H1).
fn facts(schema_valid: bool) -> Facts {
    Facts {
        all_predecessors_done: true,
        free_capacity: true,
        schema_valid,
        every_finding_disposed: false,
        repair_valid: false,
    }
}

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

fn nonce() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn log_path(repo: &Path) -> PathBuf {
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
        "AllGatesPass" => format!(
            "The gates pass, and no reviewer ran in this slice. Review the branch of the worktree {} and merge it.",
            record.worktree.clone().unwrap_or_default()
        ),
        "GateFails" => format!("A gate fails and no retry is left:\n{log}"),
        "NeedInfo" => "The session asks for information, failed, or lists a deviation: read its result file.".into(),
        "TimeoutOrBudgetSpent" => "The session ran past its timeout. Its worktree is kept.".into(),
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

/// The first line that a git command prints.
fn git_line(repo: &Path, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git {args:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default().to_string())
}

/// What a session could change outside its worktree: the hash of every file under `plan/`, the main checkout's commit
/// and `git status`, and the git configuration, attributes and hooks, which every worktree shares with the main checkout. The driver writes neither while the session runs.
fn outside_state(repo: &Path) -> Result<Vec<String>, String> {
    let mut seen = Vec::new();
    let git_dir = repo.join(git_line(repo, &["rev-parse", "--git-common-dir"])?);
    let mut dirs = vec![repo.join("plan"), git_dir.join("hooks"), git_dir.join("info")];
    seen.push(format!("config {}", file_sha256(&git_dir.join("config")).unwrap_or_default()));
    seen.push(format!("HEAD {}", git_line(repo, &["rev-parse", "HEAD"])?));
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                seen.push(format!("{} {}", path.display(), file_sha256(&path).unwrap_or_default()));
            }
        }
    }
    seen.sort();
    let out = std::process::Command::new("git")
        .args(["status", "--porcelain=v1", "--untracked-files=all"])
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git status: {e}"))?;
    seen.push(String::from_utf8_lossy(&out.stdout).into_owned());
    Ok(seen)
}

/// Commit what the worktree holds on its branch, so the gates run on a commit and the branch exists for the owner.
/// The brief and the result files are left out. Nothing to commit is no error.
fn commit_worktree(worktree: &Path, operation: &str, phase: u32) -> Result<(), String> {
    // A session can delete the worktree's `.git` file. Git would then find the main checkout, one level up.
    let top = git_line(worktree, &["rev-parse", "--show-toplevel"])?;
    if fs::canonicalize(&top).ok() != fs::canonicalize(worktree).ok() {
        return Err(format!("{} is no longer a git worktree", worktree.display()));
    }
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"])
            .args(args)
            .current_dir(worktree)
            .output()
            .map_err(|e| format!("git {args:?}: {e}"))
    };
    let add = git(&["add", "-A", "--", ".", ":(exclude).pdd/brief.json", ":(exclude).pdd/result-*"])?;
    if !add.status.success() {
        return Err(format!("git add: {}", String::from_utf8_lossy(&add.stderr)));
    }
    if git(&["diff", "--cached", "--quiet"])?.status.success() {
        return Ok(());
    }
    let msg = format!("pdd: {operation}, phase {phase}");
    let commit = git(&["commit", "-q", "--no-verify", "-m", &msg])?;
    if commit.status.success() { Ok(()) } else { Err(format!("git commit: {}", String::from_utf8_lossy(&commit.stderr))) }
}

/// Run the worker session of the live phase and return its event, tagged with the phase the session started in.
fn run_session(repo: &Path, op: &Operation, record: &mut OpRecord, s: &Settings) -> Result<(u32, Event, bool), String> {
    let phase = record.phase;
    let worktree = repo.join(".pdd").join("work").join(format!("{}-{phase}", record.operation));
    // A restart in Running finds the worktree of the live phase, and runs the session in it again (H4).
    let worktree = match &record.base {
        Some(_) if worktree.is_dir() => worktree,
        _ => {
            let base = git_line(repo, &["rev-parse", "--verify", "HEAD^{commit}"])?;
            let path = create_worktree(repo, &record.operation, phase, &base)?;
            record.base = Some(base);
            path
        }
    };
    record.worktree = Some(worktree.display().to_string());
    store_record(repo, record)?;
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
        answer: None,
    };
    let brief_path = write_brief(&worktree, &brief).map_err(|ps| {
        ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; ")
    })?;
    let before = outside_state(repo)?;
    let end = run_worker(&s.worker_command, &worktree, &brief_path, &brief, s.worker_timeout);
    let (ev, schema_valid) = event_of(&end);
    if outside_state(repo)? != before && !matches!(ev, Event::TimeoutOrBudgetSpent) {
        // The session wrote the driver's state or the main checkout: its result does not count.
        record.failure_log =
            Some("The session changed files outside its worktree (plan/, the main checkout, or the git configuration).".into());
        store_record(repo, record)?;
        return Ok((phase, Event::ResultFileWritten, false));
    }
    if let WorkerEnd::NoValidResult(problems) = &end {
        record.failure_log =
            Some(problems.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("\n"));
        store_record(repo, record)?;
    }
    Ok((phase, ev, schema_valid))
}

/// Run the gates of the kind in the worktree, write one receipt per gate, and return the event, tagged with the
/// phase the gates started in.
fn run_gates(repo: &Path, config: &Config, record: &mut OpRecord, s: &Settings) -> Result<(u32, Event), String> {
    let phase = record.phase;
    let worktree = PathBuf::from(record.worktree.clone().ok_or("Gating with no worktree")?);
    commit_worktree(&worktree, &record.operation, phase)?;
    // The receipts that follow belong to this operation and phase (H3: the phase in each gate run).
    let entry = json!({ "type": "gate-run", "operation": record.operation, "phase": phase, "kind": record.kind, "time": now() });
    append_record(&log_path(repo), &entry).map_err(|p| format!("{}: {}", p.file, p.reason))?;
    let places = Places {
        candidate: &worktree,
        repo,
        commit: record.base.as_deref().ok_or("Gating with no base commit")?,
        record: &repo.join("plan").join("controls.json"),
        timeout: s.gate_timeout,
    };
    let run = run_kind(&config.gates, &record.kind, &places).map_err(|e| e.to_string())?;
    let mut failed = Vec::new();
    for (g, output) in run.runs.iter().zip(&run.outputs) {
        let name = String::from_utf8_lossy(&g.name).into_owned();
        let file = config.gates.iter().find(|f| f.name == name).ok_or("a gate of the run has no file")?;
        let input_hashes = file.inputs.iter().filter_map(|i| input_sha256(&worktree.join(i))).collect();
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
    let ev = match run.verdict {
        Verdict::Pass => Event::AllGatesPass,
        Verdict::Fail => Event::GateFails,
    };
    Ok((phase, ev))
}

/// Read `plan/operations/<id>.toml` from the commit `HEAD` of the main checkout. The working tree does not count, so a
/// session cannot write its own task: a task becomes real only when someone commits it on the base branch.
fn committed_operation(repo: &Path, id: &str) -> Result<Operation, String> {
    let path = format!("plan/operations/{id}.toml");
    let out = std::process::Command::new("git")
        .args(["show", &format!("HEAD:{path}")])
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git show: {e}"))?;
    if !out.status.success() {
        return Err(format!("{path} is not in the commit HEAD: write the operation file and commit it"));
    }
    read_operation(Path::new(&path), &String::from_utf8_lossy(&out.stdout))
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
    let log = log_path(repo);
    if log.exists() {
        match verify_log(&log) {
            Ok(true) => {}
            Ok(false) => return Err(format!("{}: the hash chain does not verify; the log was changed", log.display())),
            Err(p) => return Err(format!("{}: {}", p.file, p.reason)),
        }
    }
    let stored = load_record(repo, operation)?;
    if let Some(r) = &stored {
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
            "Planned" => (record.phase, Event::PredecessorFinished, facts(false)),
            "Ready" => (record.phase, Event::SlotAssigned, facts(false)),
            "Running" => {
                let (tag, ev, valid) = run_session(repo, &op, &mut record, s)?;
                (tag, ev, facts(valid))
            }
            "Gating" => {
                let (tag, ev) = run_gates(repo, config, &mut record, s)?;
                (tag, ev, facts(false))
            }
            "Blocked" => {
                // A crash may have come between the step and the pending entry: write it if it is missing.
                write_pending(repo, &record)?;
                return Ok(RunEnd::Blocked { phase: record.phase });
            }
            "Done" => return Ok(RunEnd::Done { worktree: record.worktree.clone() }),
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
