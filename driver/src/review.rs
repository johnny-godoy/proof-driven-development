//! The reviewer session: a fresh session reads the change that passed the gates, and gives its findings (proposal 0010,
//! part 4).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether the review leaves nothing open
//! (`pdd_core::facts::decide::every_finding_disposed`, PROVEN ON CODE).
//!
//! The reviewer works in a checkout of the commit, outside the repository and with no history, so the implementer's
//! notes and result file are not in it. The driver removes the checkout after the session. The permission to read is not
//! a sandbox: a session that looks for the notes elsewhere on this computer can find them.

use crate::config::Operation;
use crate::gates::checkout;
use crate::operation::{log_path, nonce, now, outside_state, store_record, Finding, OpRecord, Settings, OUTSIDE};
use crate::receipts::append_record;
use crate::worker::{run_worker, write_brief, Brief, WorkerEnd};
use pdd_core::facts::decide::ExecReviewEnd;
use serde_json::json;
use std::fs;
use std::path::Path;
use std::process::Command;

pub const REVIEWER_FILE: &str = ".claude/agents/reviewer.md";
const CHANGE: &str = ".pdd/change.diff";

/// The output of a git command that must succeed, as raw bytes.
fn git(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .arg("--no-replace-objects")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|e| format!("git {args:?}: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Review `commit`, store the findings in the record, log how the review ended, and return the end for the core.
pub fn run_reviewer(
    repo: &Path,
    op: &Operation,
    record: &mut OpRecord,
    commit: &str,
    s: &Settings,
) -> Result<ExecReviewEnd, String> {
    let phase = record.phase;
    let base = record.base.clone().ok_or("a review with no base commit")?;
    let dir = checkout(repo, commit)?;
    fs::create_dir_all(dir.path().join(".pdd")).map_err(|e| e.to_string())?;
    let diff = git(repo, &["diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--binary", &base, commit, "--"])?;
    fs::write(dir.path().join(CHANGE), diff).map_err(|e| format!("{CHANGE}: {e}"))?;
    // The reviewer's instructions come from the base commit, so the reviewed change cannot rewrite them.
    let agent = git(repo, &["show", &format!("{base}:{REVIEWER_FILE}")])
        .map_err(|_| format!("{REVIEWER_FILE} is not in the commit that the operation started from"))?;
    let agent_path = dir.path().join(REVIEWER_FILE);
    fs::create_dir_all(agent_path.parent().unwrap()).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&agent_path);
    fs::write(&agent_path, agent).map_err(|e| format!("{REVIEWER_FILE}: {e}"))?;
    let brief = Brief {
        operation: record.operation.clone(),
        kind: record.kind.clone(),
        phase,
        position: "reviewer".into(),
        agent_file: REVIEWER_FILE.into(),
        task: op.task.clone(),
        inputs: op.inputs.clone(),
        outputs: op.outputs.clone(),
        result_file: format!(".pdd/result-{phase}-{}.json", nonce()),
        result_schema: ".pdd/schemas/result.schema.json".into(),
        budget_seconds: s.worker_timeout.as_secs(),
        failure_log: None,
        answer: None,
        change: Some(CHANGE.into()),
        decided: record.decided.clone(),
    };
    let brief_path = write_brief(dir.path(), &brief)
        .map_err(|ps| ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "))?;
    let before = outside_state(repo)?;
    let ran = run_worker(&s.worker_command, dir.path(), &brief_path, &brief, s.worker_timeout);
    let mut findings = Vec::new();
    let (end, why) = if outside_state(repo)? != before {
        (ExecReviewEnd::NoValidResult, OUTSIDE.to_string())
    } else {
        match ran {
            WorkerEnd::TimedOut => (ExecReviewEnd::TimedOut, "the reviewer ran past its timeout".into()),
            WorkerEnd::NoValidResult(ps) => (
                ExecReviewEnd::NoValidResult,
                ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("\n"),
            ),
            WorkerEnd::Result(r) if r.status != "done" || !r.events.is_empty() => (
                ExecReviewEnd::NoValidResult,
                format!("the reviewer did not finish: {}", [r.open_questions, r.concerns, r.notes].concat().join("; ")),
            ),
            WorkerEnd::Result(r) => {
                findings = (1..).zip(r.findings).map(|(number, text)| Finding { number, text }).collect();
                let numbers = findings.iter().map(|f| f.number).collect();
                (ExecReviewEnd::ValidResult { phase, findings: numbers }, String::new())
            }
        }
    };
    let entry = json!({
        "type": "review", "operation": record.operation, "phase": phase, "commit": commit,
        "valid": matches!(end, ExecReviewEnd::ValidResult { .. }), "findings": findings, "time": now(),
    });
    append_record(&log_path(repo), &entry).map_err(|p| format!("{}: {}", p.file, p.reason))?;
    record.findings = findings;
    record.failure_log = if why.is_empty() { None } else { Some(why) };
    store_record(repo, record)?;
    Ok(end)
}
