//! The reviewer session: a fresh session reads the change that passed the gates, and gives its findings (proposal 0010,
//! part 4).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether the review leaves nothing open
//! (`pdd_core::facts::decide::every_finding_disposed`, PROVEN ON CODE).
//!
//! The reviewer works in a checkout of the commit, outside the repository and with no history, so the implementer's
//! result file, which holds its notes, is not in it. What the implementer wrote in a file of the change is. The driver removes the checkout after the session. The permission to read is not
//! a sandbox: a session that looks for the notes elsewhere on this computer can find them.

use crate::agent_files::AgentFile;
use crate::config::Operation;
use crate::gates::{checkout, TempDir};
use crate::git::git_bytes;
use crate::operation::{new_mark, nonce, now, Finding, OpRecord, Settings, Start};
use crate::own_writes::OwnWrites;
use crate::repair::Answered;
use crate::unit_branch::{session_folder, visible_change};
use crate::worker::{real_parents, write_session_files, Brief, WorkerEnd, AGENT_COPY, SCHEMA_COPY};
use pdd_core::facts::decide::ExecReview;
use pdd_core::facts::spec::{SessionEnd, Standing};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const CHANGE: &str = ".pdd/change.diff";

/// The files that Claude Code reads as instructions or settings when it finds them in a repository.
pub(crate) fn gives_instructions(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    matches!(parts.next(), Some("CLAUDE.md" | "CLAUDE.local.md" | "AGENTS.md" | ".mcp.json" | ".claude"))
        || parts.any(|p| p == ".claude")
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
        fs::write(dir.join(&path), git_bytes(repo, &["show", &format!("{base}:{path}")])?)
            .map_err(|e| format!("{path}: {e}"))?;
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
            _folder: None,
        }
    }
}

/// How the reviewer of the live phase ended.
enum ReviewEnd {
    /// No reviewer session started.
    NoReviewer,
    TimedOut,
    NoValidResult,
    /// The reviewer gave a valid result with this number of findings.
    Valid { findings: usize },
}

impl ReviewEnd {
    /// What the core needs to know about a review of `commit`. Each finding is open: the reviewer does not say yet which one is
    /// small, and an answer starts a new attempt with a new review (proposal 0026 changes both).
    fn of(&self, commit: &str) -> ExecReview {
        let (session, findings) = match self {
            Self::NoReviewer => return ExecReview::NoReviewer,
            Self::TimedOut => (SessionEnd::TimedOut, 0),
            Self::NoValidResult => (SessionEnd::NoValidResult, 0),
            Self::Valid { findings } => (SessionEnd::Valid, *findings),
        };
        ExecReview::Read {
            sessions: vec![session],
            version: commit.as_bytes().to_vec(),
            findings: vec![Standing::Open; findings],
        }
    }
}

/// Prepare the review of `commit`. When `pdd.toml` turned the reviewer off, `agent` is `None`: give the end of the review instead.
pub(crate) fn begin_review(
    writes: &mut OwnWrites,
    op: &Operation,
    record: &mut OpRecord,
    commit: &str,
    s: &Settings,
    agent: Option<&AgentFile>,
) -> Result<Result<Review, ExecReview>, String> {
    let repo = &writes.repo().to_path_buf();
    let phase = record.phase;
    let base = record.base.clone().ok_or("a review with no base commit")?;
    let Some(agent) = agent else {
        let why = "pdd.toml turns the reviewer off".into();
        return finish(writes, record, commit, ReviewEnd::NoReviewer, vec![], why).map(Err);
    };
    let (dir, diff) = if let Some(step) = &op.step {
        // The folder of the position and a diff of the same files: a reviewer of a unit must not see the mutants. No step
        // of a unit can change an instruction file.
        let dir = session_folder(repo, &step.unit, step.position, commit)?;
        (dir, visible_change(repo, &step.unit, step.position, &step.start, commit)?)
    } else {
        let dir = checkout(repo, commit)?;
        instructions_of_base(repo, &base, commit, dir.path())?;
        let show = ["diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--ignore-submodules=none", "--binary"];
        (dir, git_bytes(repo, &[&show[..], &[&base, commit, "--"]].concat())?)
    };
    real_parents(dir.path(), CHANGE)?;
    let _ = fs::remove_file(dir.path().join(CHANGE));
    fs::write(dir.path().join(CHANGE), diff).map_err(|e| format!("{CHANGE}: {e}"))?;
    let brief = Brief {
        operation: record.operation.clone(),
        kind: record.kind.clone(),
        phase,
        unit: record.unit.clone(),
        position: "reviewer".into(),
        agent_file: AGENT_COPY.into(),
        task: op.task.clone(),
        inputs: op.inputs.clone(),
        outputs: op.outputs.clone(),
        result_file: format!(".pdd/result-{phase}-{}.json", nonce()),
        result_schema: SCHEMA_COPY.into(),
        budget_seconds: s.worker_timeout.as_secs(),
        failure_log: None,
        answer: None,
        change: Some(CHANGE.into()),
        decided: [record.decided.clone(), answers_from_decisions(record)].concat(),
    };
    let brief_path = write_session_files(dir.path(), &brief, &agent.text)
        .map_err(|ps| ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "))?;
    // The receipts name the agent file of the worker. This entry names the one of the reviewer.
    writes.log(&json!({
        "type": "review-start", "operation": record.operation, "phase": phase, "agent": agent.used, "time": now(),
    }))?;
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
) -> Result<ExecReview, String> {
    let mut findings = Vec::new();
    let (end, why) = if let Some(why) = changed {
        (ReviewEnd::NoValidResult, why)
    } else {
        match ran {
            WorkerEnd::NotStarted(p) => (ReviewEnd::NoReviewer, format!("{}: {}", p.file, p.reason)),
            WorkerEnd::TimedOut => (ReviewEnd::TimedOut, "the reviewer ran past its timeout".into()),
            WorkerEnd::NoValidResult(ps) => (
                ReviewEnd::NoValidResult,
                ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("\n"),
            ),
            WorkerEnd::Result(r) if r.status != "done" || !r.events.is_empty() => (
                ReviewEnd::NoValidResult,
                format!("the reviewer did not finish: {}", [r.open_questions, r.concerns, r.notes].concat().join("; ")),
            ),
            WorkerEnd::Result(r) => {
                findings = (1..).zip(r.findings).map(|(number, text)| Finding { number, text }).collect();
                (ReviewEnd::Valid { findings: findings.len() }, String::new())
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
    end: ReviewEnd,
    findings: Vec<Finding>,
    why: String,
) -> Result<ExecReview, String> {
    let name = match &end {
        ReviewEnd::NoReviewer => "no reviewer",
        ReviewEnd::TimedOut => "timeout",
        ReviewEnd::NoValidResult => "no valid result",
        ReviewEnd::Valid { .. } => "valid",
    };
    let entry = json!({
        "type": "review", "operation": record.operation, "phase": record.phase, "commit": commit,
        "end": name, "findings": findings, "why": why, "time": now(),
    });
    writes.log(&entry)?;
    record.findings = findings;
    let why = if why.is_empty() { None } else { Some(why) };
    record.no_reviewer = if let ReviewEnd::NoReviewer = end { why.clone() } else { None };
    record.failure_log = why;
    writes.store(record)?;
    Ok(end.of(commit))
}
/// The reviewer looks at each one with fresh eyes, because no program can see whether a quote fits a question.
fn answers_from_decisions(record: &OpRecord) -> Vec<String> {
    let line = |a: &Answered| {
        format!(
            "No finding, but an answer that pdd took from an earlier decision. The session asked: {} pdd answered with the owner's words in \
             {}: \"{}\" Report a finding when these words are about another case.",
            a.question, a.file, a.quote
        )
    };
    record.answered.iter().map(line).collect()
}
