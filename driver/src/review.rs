//! The reviewer session: a fresh session reads the change that passed the gates, and gives its findings (proposal 0010,
//! part 4).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether the review leaves nothing open
//! (`pdd_core::facts::decide::every_finding_disposed`, PROVEN ON CODE).
//!
//! The reviewer works in a checkout of the commit, outside the repository and with no history, so the implementer's
//! result file, which holds its notes, is not in it. What the implementer wrote in a file of the change is. The driver removes the checkout after the session. The permission to read is not
//! a sandbox: a session that looks for the notes elsewhere on this computer can find them.

use crate::config::Operation;
use crate::gates::{checkout, TempDir};
use crate::git::{entry_type, git_bytes};
use crate::operation::{new_mark, nonce, now, Finding, OpRecord, Settings, Start};
use crate::own_writes::OwnWrites;
use crate::worker::{write_brief, Brief, WorkerEnd};
use pdd_core::facts::decide::ExecReviewEnd;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

pub const REVIEWER_FILE: &str = ".claude/agents/reviewer.md";
const CHANGE: &str = ".pdd/change.diff";

/// The files that Claude Code reads as instructions or settings when it finds them in a repository.
fn gives_instructions(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    matches!(parts.next(), Some("CLAUDE.md" | "CLAUDE.local.md" | "AGENTS.md" | ".mcp.json" | ".claude"))
        || parts.any(|p| p == ".claude")
}

/// Make each directory above `path` a real one. A link or a file that the change put there goes away, so the driver never
/// writes through a link to a place outside `dir`.
fn real_parents(dir: &Path, path: &str) -> Result<(), String> {
    let mut at = dir.to_path_buf();
    for part in Path::new(path).parent().into_iter().flat_map(Path::components) {
        at.push(part);
        if !fs::symlink_metadata(&at).is_ok_and(|m| m.is_dir()) {
            let _ = fs::remove_file(&at);
            fs::create_dir(&at).map_err(|e| format!("{}: {e}", at.display()))?;
        }
    }
    Ok(())
}

/// Put the instruction files of `base` in the checkout of `commit`, in place of those of `commit`. The change is what the
/// reviewer reads, so it must not tell the reviewer what to do. The diff still shows what the change did to them.
fn instructions_of_base(repo: &Path, base: &str, commit: &str, dir: &Path) -> Result<(), String> {
    let files = |at: &str| -> Result<Vec<String>, String> {
        let out = git_bytes(repo, &["ls-tree", "-r", "-z", "--name-only", at])?;
        let names = out.split(|b| *b == 0).filter_map(|n| std::str::from_utf8(n).ok());
        Ok(names.filter(|n| gives_instructions(n)).map(str::to_string).collect())
    };
    for path in files(commit)? {
        fs::remove_file(dir.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    }
    for path in files(base)? {
        real_parents(dir, &path)?;
        fs::write(dir.join(&path), git_bytes(repo, &["show", &format!("{base}:{path}")])?).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

/// A reviewer session that is ready to start.
pub(crate) struct Review {
    commit: String,
    dir: TempDir,
    brief: Brief,
    brief_path: PathBuf,
    mark: String,
}

impl Review {
    pub(crate) fn start(&self) -> Start {
        Start {
            dir: self.dir.path().to_path_buf(),
            brief_path: self.brief_path.clone(),
            brief: self.brief.clone(),
            mark: self.mark.clone(),
        }
    }
}

/// Prepare the review of `commit`. When the repository has no reviewer, give the end of the review instead.
pub(crate) fn begin_review(
    writes: &mut OwnWrites,
    op: &Operation,
    record: &mut OpRecord,
    commit: &str,
    s: &Settings,
) -> Result<Result<Review, ExecReviewEnd>, String> {
    let repo = &writes.repo().to_path_buf();
    let phase = record.phase;
    let base = record.base.clone().ok_or("a review with no base commit")?;
    if entry_type(repo, &base, REVIEWER_FILE)?.is_none() {
        let why = format!("the repository has no {REVIEWER_FILE}");
        return finish(writes, record, commit, ExecReviewEnd::NoReviewer, vec![], why).map(Err);
    }
    let dir = checkout(repo, commit)?;
    instructions_of_base(repo, &base, commit, dir.path())?;
    let show = ["diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--ignore-submodules=none", "--binary"];
    let diff = git_bytes(repo, &[&show[..], &[&base, commit, "--"]].concat())?;
    real_parents(dir.path(), CHANGE)?;
    let _ = fs::remove_file(dir.path().join(CHANGE));
    fs::write(dir.path().join(CHANGE), diff).map_err(|e| format!("{CHANGE}: {e}"))?;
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
    let mark = new_mark(record);
    record.running = Some(mark.clone());
    writes.store(record)?;
    Ok(Ok(Review { commit: commit.into(), dir, brief, brief_path, mark }))
}

/// Store the findings of a review that ended, log how it ended, and return the end for the core. `changed` says what
/// changed outside while the reviewer ran; the review does not count then.
pub(crate) fn finish_review(
    writes: &mut OwnWrites,
    record: &mut OpRecord,
    review: Review,
    ran: WorkerEnd,
    changed: Option<String>,
) -> Result<ExecReviewEnd, String> {
    let phase = review.brief.phase;
    let mut findings = Vec::new();
    let (end, why) = if let Some(why) = changed {
        (ExecReviewEnd::NoValidResult, why)
    } else {
        match ran {
            WorkerEnd::NotStarted(p) => (ExecReviewEnd::NoReviewer, format!("{}: {}", p.file, p.reason)),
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
    record.running = None;
    finish(writes, record, &review.commit, end, findings, why)
}

/// Log how the review ended and store it in the record. `why` is empty for a valid review.
fn finish(
    writes: &mut OwnWrites,
    record: &mut OpRecord,
    commit: &str,
    end: ExecReviewEnd,
    findings: Vec<Finding>,
    why: String,
) -> Result<ExecReviewEnd, String> {
    let name = match &end {
        ExecReviewEnd::NoReviewer => "no reviewer",
        ExecReviewEnd::TimedOut => "timeout",
        ExecReviewEnd::NoValidResult => "no valid result",
        ExecReviewEnd::ValidResult { .. } => "valid",
    };
    let entry = json!({
        "type": "review", "operation": record.operation, "phase": record.phase, "commit": commit,
        "end": name, "findings": findings, "why": why, "time": now(),
    });
    writes.log(&entry)?;
    record.findings = findings;
    let why = if why.is_empty() { None } else { Some(why) };
    record.no_reviewer = if let ExecReviewEnd::NoReviewer = end { why.clone() } else { None };
    record.failure_log = why;
    writes.store(record)?;
    Ok(end)
}
