//! The operation loop: one operation from Planned to Done or to a block, with the verified core taking every decision
//! (proposal 0009, the first slice, steps 2 to 5; decision 0008).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The driver asks `pdd_core::events::filter::filtered_step`
//! for each event: the core drops an event of an older phase, refuses a phase it never gave, or steps the state
//! machine and gives the new state, the action and the new filter in one value. The driver then stores the operation
//! and its filter, appends the event to the log, and only then does what the action asks (review finding H4: store
//! before acting).
//!
//! What this slice does not do yet, and why:
//! - No scheduler and no predecessors: the driver tags "A predecessor finishes" and "The schedule assigns a slot"
//!   itself, with the facts "All predecessors Done" and "The position has free capacity" true, because the run has
//!   one operation.
//! - No orchestrator: a block writes the event to `plan/pending.jsonl` for the owner and stops the driver.
//! - No push, no CI and no reviewer: "Push the branch, start CI and the reviewer" runs the gates of the kind in the
//!   worktree, as the first slice says (step 3). With no reviewer, the fact "Every review finding has a disposition"
//!   is true, so the driver does not merge on Done: "Merge, release successors, re-solve" stops the driver with the
//!   branch ready, and the owner reviews and merges it (review finding H1: no merge without a review).

use crate::config::{Config, Problem};
use crate::gates::{file_sha256, result_name, run_kind, Places};
use crate::receipts::{append_record, write_receipt, Receipt};
use crate::start::check;
use crate::worker::{create_worktree, event_of, run_worker, write_brief, Brief};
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
}

/// How a run of the driver ended.
#[derive(Debug, PartialEq, Eq)]
pub enum RunEnd {
    /// The operation is Done; its branch waits for the owner's review and merge.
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
    /// The position of the worker and its prompt file, written into the brief.
    pub position: String,
    pub agent_file: String,
    /// The inputs of the operation, by repository path.
    pub inputs: Vec<String>,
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

/// The facts of one event in this slice. Only the guard of the event's own row matters to the machine.
fn facts(schema_valid: bool) -> Facts {
    Facts {
        all_predecessors_done: true,
        free_capacity: true,
        schema_valid,
        every_finding_disposed: true,
        repair_valid: false,
    }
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
    let (outcome, stepped) = match out {
        FilteredStep::Dropped => ("dropped", Stepped::Dropped),
        FilteredStep::Refused { reason } => ("refused", Stepped::Refused(reason)),
        FilteredStep::Stepped { result, filter } => {
            record.state = state_name(&result.op.state).to_string();
            record.retries_left = result.op.retries_left;
            record.blocks = result.op.blocks;
            record.phase = filter.phase;
            store_record(repo, record)?;
            ("stepped", Stepped::Moved(result.action))
        }
    };
    let action = match &stepped {
        Stepped::Moved(a) => action_name(a),
        _ => "",
    };
    let entry = json!({
        "type": "event", "operation": record.operation, "tag": tag_phase, "event": name, "outcome": outcome,
        "state": record.state, "phase": record.phase, "action": action, "time": now(),
    });
    append_record(&log_path(repo), &entry).map_err(|p| format!("{}: {}", p.file, p.reason))?;
    Ok(stepped)
}

/// Write a block for the owner: the operation, the phase the block opened, the event and where the machine routes it.
fn write_pending(repo: &Path, record: &OpRecord, event: &str, route: &str) -> Result<(), String> {
    let path = repo.join("plan").join("pending.jsonl");
    let line = json!({
        "operation": record.operation, "phase": record.phase, "event": event, "route": route,
        "worktree": record.worktree, "time": now(),
    });
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    text.push_str(&line.to_string());
    text.push('\n');
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Run the worker session of the live phase and return its event, tagged with the phase the session started in.
fn run_session(repo: &Path, record: &mut OpRecord, s: &Settings) -> Result<(u32, Event, bool), String> {
    let phase = record.phase;
    let worktree = repo.join(".pdd").join("work").join(format!("{}-{phase}", record.operation));
    // A restart in Running finds the worktree of the live phase, and runs the session in it again (H4).
    let worktree = if worktree.is_dir() { worktree } else { create_worktree(repo, &record.operation, phase)? };
    record.worktree = Some(worktree.display().to_string());
    store_record(repo, record)?;
    let brief = Brief {
        operation: record.operation.clone(),
        kind: record.kind.clone(),
        phase,
        position: s.position.clone(),
        agent_file: s.agent_file.clone(),
        inputs: s.inputs.clone(),
        result_file: format!(".pdd/result-{phase}.json"),
        result_schema: ".pdd/schemas/result.schema.json".into(),
        budget_seconds: s.worker_timeout.as_secs(),
        failure_log: record.failure_log.clone(),
    };
    let brief_path = write_brief(&worktree, &brief).map_err(|ps| {
        ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; ")
    })?;
    let end = run_worker(&s.worker_command, &worktree, &brief_path, &brief, s.worker_timeout);
    let (ev, schema_valid) = event_of(&end);
    Ok((phase, ev, schema_valid))
}

/// Run the gates of the kind in the worktree, write one receipt per gate, and return the event, tagged with the
/// phase the gates started in.
fn run_gates(repo: &Path, config: &Config, record: &mut OpRecord, s: &Settings) -> Result<(u32, Event), String> {
    let phase = record.phase;
    let worktree = PathBuf::from(record.worktree.clone().ok_or("Gating with no worktree")?);
    let places = Places {
        candidate: &worktree,
        controls_root: &repo.join(".pdd").join("controls"),
        record: &repo.join("plan").join("controls.json"),
        timeout: s.gate_timeout,
    };
    let run = run_kind(&config.gates, &record.kind, &places).map_err(|e| e.to_string())?;
    let mut failed = Vec::new();
    for g in &run.runs {
        let name = String::from_utf8_lossy(&g.name).into_owned();
        let file = config.gates.iter().find(|f| f.name == name).ok_or("a gate of the run has no file")?;
        let input_hashes = file.inputs.iter().filter_map(|i| file_sha256(&worktree.join(i))).collect();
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
            failed.push(format!("{name}: {}", result_name(&g.result)));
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

/// Run `operation` of `kind` until it is Done, Blocked or Cancelled, or the driver must stop. A stored record is
/// picked up where it stopped.
pub fn run_operation(repo: &Path, config: &Config, operation: &str, kind: &str, s: &Settings) -> Result<RunEnd, String> {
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
                let (tag, ev, valid) = run_session(repo, &mut record, s)?;
                (tag, ev, facts(valid))
            }
            "Gating" => {
                let (tag, ev) = run_gates(repo, config, &mut record, s)?;
                (tag, ev, facts(false))
            }
            "Blocked" => return Ok(RunEnd::Blocked { phase: record.phase }),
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
                    write_pending(repo, &record, name, action_name(&action))?;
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
