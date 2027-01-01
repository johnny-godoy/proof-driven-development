//! The planner session: a fresh session reads why a task is stuck and proposes one repair of the plan (proposal 0023, section 1).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). `repair.rs` hands the proposal to the core, which decides whether it counts.
//!
//! The planner works in a folder outside the repository. It gets the task, the reason, the plan, the decisions and the names of the
//! files, and no code, so it cannot do the work itself. That is not a sandbox: a session that looks for the code elsewhere on this
//! computer can find it.

use crate::agent_files::AgentFile;
use crate::config::{check_toml, Config};
use crate::gates::TempDir;
use crate::git::git_bytes;
use crate::operation::{new_mark, nonce, now, OpRecord, Settings, Start};
use crate::own_writes::OwnWrites;
use crate::postponed::path_of;
use crate::repair::{file_names, protected_paths, Proposed};
use crate::start::KindPlan;
use crate::unit_state::{file_text, KINDS};
use crate::waits::Plan;
use crate::worker::{write_session_files, Brief, WorkerEnd, AGENT_COPY, SCHEMA_COPY};
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const REPAIR_SCHEMA: &str = include_str!("../../.pdd/schemas/repair.schema.json");
const REPAIRS_SCHEMA: &str = include_str!("../../.pdd/schemas/repairs.schema.json");
/// What `pdd init` writes, and what counts in a project without the file.
const REPAIRS: &str = include_str!("../../.pdd/repairs.toml");
const REPAIRS_FILE: &str = ".pdd/repairs.toml";
const PROPOSAL: &str = "repair.toml";

#[derive(Debug, Deserialize)]
struct Allowed {
    repair: Vec<AllowedRepair>,
}

#[derive(Debug, Deserialize)]
struct AllowedRepair {
    name: String,
    does: String,
}

/// Read the text of `.pdd/repairs.toml`.
fn read_allowed(text: &str) -> Result<Allowed, String> {
    let json = check_toml(Path::new(REPAIRS_FILE), text, REPAIRS_SCHEMA)
        .map_err(|p| format!("{REPAIRS_FILE}: {}", p[0].reason))?;
    serde_json::from_value(json).map_err(|e| format!("{REPAIRS_FILE}: {e}"))
}

/// Read the text of a proposal.
pub(crate) fn read_proposal(text: &str) -> Result<Proposed, String> {
    let json =
        check_toml(Path::new(PROPOSAL), text, REPAIR_SCHEMA).map_err(|p| format!("{PROPOSAL}: {}", p[0].reason))?;
    serde_json::from_value(json).map_err(|e| format!("{PROPOSAL}: {e}"))
}

/// A planner session that is ready to start.
pub(crate) struct Planning {
    pub(crate) phase: u32,
    pub(crate) mark: String,
    dir: TempDir,
    brief: Brief,
    brief_path: PathBuf,
    allowed: Allowed,
}

impl Planning {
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

/// Prepare the planner session for the open block of `record`. `None` when `.pdd/repairs.toml` allows no repair.
pub(crate) fn begin(
    writes: &mut OwnWrites,
    config: &Config,
    kinds: &[KindPlan],
    plan: &Plan,
    how_far: &str,
    record: &mut OpRecord,
    s: &Settings,
    agent: &AgentFile,
) -> Result<Option<Planning>, String> {
    let repo = &writes.repo().to_path_buf();
    let allowed = read_allowed(&file_text(repo, &plan.commit, REPAIRS_FILE)?.unwrap_or_else(|| REPAIRS.into()))?;
    if allowed.repair.is_empty() {
        return Ok(None);
    }
    let dir = TempDir::new("planner").map_err(|e| e.to_string())?;
    let mut inputs = Vec::new();
    let mut put = |path: &str, text: &[u8]| -> Result<(), String> {
        let file = dir.path().join(path);
        fs::create_dir_all(file.parent().unwrap_or(dir.path()))
            .and_then(|()| fs::write(&file, text))
            .map_err(|e| format!("{path}: {e}"))?;
        inputs.push(path.to_string());
        Ok(())
    };
    let why = record.pending.as_ref().map(|p| p.why.clone()).unwrap_or_default();
    let log = record
        .failures_so_far()
        .filter(|l| !why.contains(l.as_str()))
        .map(|l| format!("\n\n# Its attempts\n\n{l}"))
        .unwrap_or_default();
    put("block.md", format!("# Why {} is stuck\n\n{why}{log}\n", record.operation).as_bytes())?;
    let repairs: Vec<String> = allowed.repair.iter().map(|r| format!("- `{}`: {}", r.name, r.does)).collect();
    let known: Vec<&str> = kinds
        .iter()
        .filter(|k| !k.gates.is_empty() && !KINDS.contains(&k.kind.as_str()))
        .map(|k| k.kind.as_str())
        .collect();
    let limits = format!(
        "# What a repair may do\n\n{}\n\nAt most {} new tasks.\n\nKinds of a task: {}\n\n# Paths that no new task may change\n\n{}\n",
        repairs.join("\n"),
        config.project.plan.most_new_tasks(),
        known.join(", "),
        protected_paths(repo, config, &plan.commit)?.join("\n"),
    );
    put("limits.md", limits.as_bytes())?;
    put("plan.md", format!("# How far the other work of the plan is\n\n{how_far}\n").as_bytes())?;
    put("files.txt", file_names(repo, &plan.commit)?.as_bytes())?;
    put("repair-schema.json", REPAIR_SCHEMA.as_bytes())?;
    for path in file_names(repo, &plan.commit)?.lines() {
        let is_text = [".md", ".toml"].iter().any(|end| path.ends_with(end));
        if is_text
            && ["plan/operations/", "plan/units/", "decisions/", "requirements/"].iter().any(|d| path.starts_with(d))
        {
            put(path, &git_bytes(repo, &["show", &format!("{}:{path}", plan.commit)])?)?;
        }
    }
    // A repair can have added tasks that no commit has yet.
    for op in &plan.operations {
        if !dir.path().join(path_of(&op.id)).exists() {
            let text =
                format!("id = {:?}\ntask = {:?}\noutputs = {:?}\nafter = {:?}\n", op.id, op.task, op.outputs, op.after);
            let file = dir.path().join(path_of(&op.id));
            fs::create_dir_all(file.parent().unwrap_or(dir.path()))
                .and_then(|()| fs::write(&file, text))
                .map_err(|e| e.to_string())?;
        }
    }
    let phase = record.phase;
    let brief = Brief {
        operation: record.operation.clone(),
        kind: record.kind.clone(),
        phase,
        unit: None,
        position: crate::agent_files::PLANNER.into(),
        agent_file: AGENT_COPY.into(),
        task: format!(
            "The task {} is stuck. Propose one repair in {PROPOSAL}, in the form of repair-schema.json. Its file is {}. \
             When no allowed repair helps, end with the status need-info, and write the question for the owner in open_questions.",
            record.operation,
            path_of(&record.operation)
        ),
        inputs,
        outputs: vec![PROPOSAL.into()],
        result_file: format!(".pdd/result-{phase}-{}.json", nonce()),
        result_schema: SCHEMA_COPY.into(),
        budget_seconds: s.worker_timeout.as_secs(),
        failure_log: None,
        answer: None,
        change: None,
        decided: record.decided.clone(),
    };
    let brief_path = write_session_files(dir.path(), &brief, &agent.text)
        .map_err(|ps| ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "))?;
    writes.log(&json!({
        "type": "planner-start", "operation": record.operation, "phase": phase, "agent": agent.used, "time": now(),
    }))?;
    let mark = new_mark(record);
    record.running = Some(mark.clone());
    writes.store(record)?;
    Ok(Some(Planning { phase, mark, dir, brief, brief_path, allowed }))
}

/// What the session proposes, or why there is nothing to check, in words for the owner.
pub(crate) fn proposal(planning: &Planning, end: WorkerEnd) -> Result<Proposed, String> {
    let list = |ps: &[crate::config::Problem]| ps.iter().map(|p| p.reason.clone()).collect::<Vec<_>>().join("; ");
    match end {
        WorkerEnd::NotStarted(p) => Err(format!("its session did not start: {}", p.reason)),
        WorkerEnd::TimedOut => Err("its session ran past its timeout".into()),
        WorkerEnd::NoValidResult(ps) => Err(format!("its session left no valid result: {}", list(&ps))),
        WorkerEnd::Result(r) if r.status != "done" || !r.events.is_empty() || !r.open_questions.is_empty() => {
            let words = [r.open_questions, r.concerns, r.notes].concat();
            Err(if words.is_empty() {
                "it found no repair".into()
            } else {
                format!("it found no repair, and it says: {}", words.join(" "))
            })
        }
        WorkerEnd::Result(_) => {
            let path = planning.dir.path().join(PROPOSAL);
            // A link could show the driver a file from somewhere else.
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                return Err(format!("its session left no {PROPOSAL}"));
            }
            let proposed = read_proposal(&fs::read_to_string(&path).map_err(|e| format!("{PROPOSAL}: {e}"))?)?;
            if !planning.allowed.repair.iter().any(|r| r.name == proposed.repair) {
                return Err(format!("{REPAIRS_FILE} does not allow the repair '{}'", proposed.repair));
            }
            Ok(proposed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_without_the_file_allows_every_repair() {
        let names: Vec<String> = read_allowed(REPAIRS).unwrap().repair.into_iter().map(|r| r.name).collect();
        assert_eq!(names, ["split", "add-task", "wait", "answer"]);
    }

    /// Each control has the file and, when it is wrong, words of the reason in `expect`.
    fn controls(name: &str, file: &str, read: impl Fn(&str) -> Result<(), String>) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls").join(name);
        let mut seen = 0;
        for control in fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            let name = control.file_name().unwrap().to_string_lossy().into_owned();
            let end = read(&fs::read_to_string(control.join(file)).unwrap());
            match fs::read_to_string(control.join("expect")) {
                Ok(why) => assert!(end.as_ref().is_err_and(|e| e.contains(why.trim())), "{name}: {end:?}"),
                Err(_) => assert_eq!(end, Ok(()), "{name}"),
            }
            assert_eq!(name.starts_with("reject-"), control.join("expect").exists(), "{name}");
            seen += 1;
        }
        assert!(seen >= 3, "{name} has only {seen} controls");
    }

    #[test]
    fn every_control_of_a_repair_and_of_the_allowed_repairs_behaves_as_expected() {
        controls("repair", PROPOSAL, |t| read_proposal(t).map(drop));
        controls("repairs", "repairs.toml", |t| read_allowed(t).map(drop));
    }
}
