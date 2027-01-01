//! Worker sessions: create the worktree of one phase, write the brief, start the session, and read its result file
//! (proposal 0009, step 2).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). It decides nothing that the core decides. It maps how a
//! session ended to one machine event and the "Schema valid" fact, and the core's `step` takes it from there.
//!
//! The driver never parses prose (docs/method.md, "Running it on Claude Code"). It drops the session's output and
//! reads only the result file, checked against `.pdd/schemas/result.schema.json`. The exit code does not count either:
//! a session that exits with an error but leaves a valid result file has a result, and a session that exits with 0
//! but leaves no valid result file has none.

use crate::config::Problem;
use crate::git::git;
use pdd_core::machine::spec::Event;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The environment variable that names the unit, for a session and for the gates of its step.
pub(crate) const UNIT: &str = "PDD_UNIT";

/// What the driver writes in the directory of a session. The session does not commit it.
pub(crate) const BRIEF: &str = ".pdd/brief.json";
pub(crate) const AGENT_COPY: &str = ".pdd/agent.md";
pub(crate) const SCHEMA_COPY: &str = ".pdd/result-schema.json";
pub(crate) const SESSION_FILES: [&str; 3] = [BRIEF, AGENT_COPY, SCHEMA_COPY];

/// The schemas, as committed. The driver checks each file against the schema of the same commit.
const BRIEF_SCHEMA: &str = include_str!("../../.pdd/schemas/brief.schema.json");
const RESULT_SCHEMA: &str = include_str!("../../.pdd/schemas/result.schema.json");

/// The brief that the driver writes for one worker session, after its schema check.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Brief {
    pub operation: String,
    pub kind: String,
    /// The phase of the event filter that the session belongs to (decision 0008).
    pub phase: u32,
    /// For a step of a unit: the id of the unit. The session has it in PDD_UNIT too, for the gate commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The position of the session, for example "implementer".
    pub position: String,
    /// The path of the agent file of the position, relative to the worktree. The driver puts a copy there.
    pub agent_file: String,
    /// What the session must do, from the operation file.
    pub task: String,
    /// The repository paths that the session reads.
    pub inputs: Vec<String>,
    /// The repository paths that the session may change (proposal 0010, part 1). The driver checks the changed paths
    /// after the session (`changes.rs`).
    pub outputs: Vec<String>,
    /// The path, relative to the worktree, where the session writes its result file.
    pub result_file: String,
    /// The path of the result schema, relative to the worktree. The driver puts a copy there.
    pub result_schema: String,
    pub budget_seconds: u64,
    /// For a retry: the failure log of the last attempt, then the logs of earlier ones. The schema has no `null`, so an absent log is no field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_log: Option<String>,
    /// After a block: the owner's answer (proposal 0010, part 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// For a reviewer: the path of the diff to review, relative to its checkout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    /// Each earlier finding that the owner decided, with the decision. The reviewer checks that an accepted one is fixed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decided: Vec<String>,
}

/// The result file of one worker session, after its schema check.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResultFile {
    /// "done", "need-info" or "failed".
    pub status: String,
    pub outputs: Vec<String>,
    /// Each one is "need-info".
    pub events: Vec<String>,
    pub notes: Vec<String>,
    pub concerns: Vec<String>,
    pub deviations: Vec<String>,
    pub findings: Vec<String>,
    pub open_questions: Vec<String>,
    /// How a visible change is shown: a script in `evidence/`, or "nothing to see, REASON". The driver writes it into the commit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_by: Option<String>,
}

impl ResultFile {
    /// A result goes to the orchestrator when its status is "need-info" or "failed", its events hold "need-info", or
    /// it lists a deviation. The method: "a deviation starts the orchestrator, and an empty field lets the driver go
    /// on" (docs/method.md, "Running it on Claude Code"). A session that says it failed is not sent to the gates.
    fn goes_to_orchestrator(&self) -> bool {
        self.status == "need-info"
            || self.status == "failed"
            || self.events.iter().any(|e| e == "need-info")
            || !self.deviations.is_empty()
    }
}

/// How a worker session ended, as the driver sees it. The driver reads only the result file, never the
/// session's prose output.
#[derive(Debug)]
pub enum WorkerEnd {
    /// The session left a result file that passed its schema.
    Result(ResultFile),
    /// The session ended without a result file, or with one that fails its schema. The problems say which.
    NoValidResult(Vec<Problem>),
    /// The command did not start, so there was no session.
    NotStarted(Problem),
    /// The session ran longer than its timeout, and the driver killed it.
    TimedOut,
}

/// The machine event and the "Schema valid" fact for a session end (decision 0008: one event per result,
/// need-info first). Result that goes to the orchestrator -> (NeedInfo, true); other Result -> (ResultFileWritten, true);
/// NoValidResult and NotStarted -> (ResultFileWritten, false), which the machine treats as an error; TimedOut ->
/// (TimeoutOrBudgetSpent, false).
pub fn event_of(end: &WorkerEnd) -> (Event, bool) {
    match end {
        WorkerEnd::Result(r) if r.goes_to_orchestrator() => (Event::NeedInfo, true),
        WorkerEnd::Result(_) => (Event::ResultFileWritten, true),
        WorkerEnd::NoValidResult(_) | WorkerEnd::NotStarted(_) => (Event::ResultFileWritten, false),
        WorkerEnd::TimedOut => (Event::TimeoutOrBudgetSpent, false),
    }
}

/// `git worktree add -b pdd/<operation>/<phase> <repo>/.pdd/work/<operation>-<phase> HEAD`. The phase is in the path
/// and the branch, so data of an old session never passes for the live one (review finding H3).
pub fn create_worktree(repo: &Path, operation: &str, phase: u32, commit: &str) -> Result<PathBuf, String> {
    let path = repo.join(".pdd").join("work").join(format!("{operation}-{phase}"));
    let branch = format!("pdd/{operation}/{phase}");
    let output = git(repo)
        .args(["worktree", "add", "-b", &branch])
        .arg(&path)
        .arg(commit)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if output.status.success() {
        Ok(path)
    } else {
        Err(format!(
            "git worktree add for {} on branch {branch} failed: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Remove the directory of a worktree and make git forget it. The branch stays. A path outside `.pdd/work/` stays too.
pub(crate) fn remove_worktree_directory(repo: &Path, path: &Path) -> Result<(), String> {
    if path.parent() == Some(repo.join(".pdd").join("work").as_path()) && path.exists() {
        fs::remove_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let _ = git(repo).args(["worktree", "prune"]).output();
    Ok(())
}

/// Remove a worktree and its branch that `create_worktree` made for this phase and that a crash left half done.
pub fn remove_worktree(repo: &Path, operation: &str, phase: u32) -> Result<(), String> {
    remove_worktree_directory(repo, &repo.join(".pdd").join("work").join(format!("{operation}-{phase}")))?;
    let branch = format!("pdd/{operation}/{phase}");
    // The branch may not exist yet: creating the worktree again reports any real problem.
    let _ = git(repo).args(["branch", "-D", &branch]).output();
    Ok(())
}

fn problem(file: &Path, reason: impl Into<String>) -> Problem {
    Problem { file: file.display().to_string(), reason: reason.into() }
}

/// Check `value` against `schema`. Reports every problem, each one with the file it came from.
fn check(value: &Value, schema: &str, source: &Path) -> Result<(), Vec<Problem>> {
    let schema: Value = serde_json::from_str(schema).expect("the committed schema is valid JSON");
    let validator = jsonschema::validator_for(&schema).expect("the committed schema is a valid JSON schema");
    let errors: Vec<Problem> = validator
        .iter_errors(value)
        .map(|e| problem(source, format!("schema: {e} at '{}'", e.instance_path)))
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Check a brief, as JSON, against the brief schema.
fn check_brief(value: &Value, source: &Path) -> Result<Brief, Vec<Problem>> {
    check(value, BRIEF_SCHEMA, source)?;
    serde_json::from_value(value.clone())
        .map_err(|e| vec![problem(source, format!("schema passed but the driver cannot read it: {e}"))])
}

/// Make each directory above `path` a real one. A link or a file that the change put there goes away, so the driver never
/// writes through a link to a place outside `dir`.
pub(crate) fn real_parents(dir: &Path, path: &str) -> Result<(), String> {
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

/// Write what one session needs in its directory: the agent file, the schema of its result, and the brief, whose path this
/// returns. A link that an earlier session left in place of one of them goes away.
pub(crate) fn write_session_files(dir: &Path, brief: &Brief, agent: &[u8]) -> Result<PathBuf, Vec<Problem>> {
    for (name, content) in [(AGENT_COPY, agent), (SCHEMA_COPY, RESULT_SCHEMA.as_bytes())] {
        let path = dir.join(name);
        real_parents(dir, name).map_err(|why| vec![problem(&path, why)])?;
        let _ = fs::remove_file(&path);
        fs::write(&path, content).map_err(|e| vec![problem(&path, format!("cannot write: {e}"))])?;
    }
    let _ = fs::remove_file(dir.join(BRIEF));
    write_brief(dir, brief)
}

/// Check the brief against its schema and write it as `<worktree>/.pdd/brief.json`; return that path.
pub fn write_brief(worktree: &Path, brief: &Brief) -> Result<PathBuf, Vec<Problem>> {
    let path = worktree.join(BRIEF);
    let value = serde_json::to_value(brief).expect("a brief is representable as JSON");
    check_brief(&value, &path)?;
    let dir = path.parent().expect("the brief path has a parent");
    fs::create_dir_all(dir).map_err(|e| vec![problem(dir, format!("cannot create: {e}"))])?;
    let text = serde_json::to_string_pretty(&value).expect("a brief serializes");
    fs::write(&path, text + "\n").map_err(|e| vec![problem(&path, format!("cannot write: {e}"))])?;
    Ok(path)
}

/// Check a result file against its schema.
pub fn read_result(path: &Path) -> Result<ResultFile, Vec<Problem>> {
    let text = fs::read_to_string(path).map_err(|e| vec![problem(path, format!("cannot read: {e}"))])?;
    let value: Value = serde_json::from_str(&text).map_err(|e| vec![problem(path, format!("not valid JSON: {e}"))])?;
    check(&value, RESULT_SCHEMA, path)?;
    serde_json::from_value(value)
        .map_err(|e| vec![problem(path, format!("schema passed but the driver cannot read it: {e}"))])
}

/// Whether `rel` is a plain relative path that stays inside the worktree: no root, no `..`.
pub(crate) fn stays_inside(rel: &str) -> bool {
    let p = Path::new(rel);
    !rel.is_empty() && p.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// How often the driver checks whether a running session has ended.
const POLL: Duration = Duration::from_millis(10);

/// Send KILL to the process group `pgid`. The session leads its own group, so its id is the group's id.
fn kill_group(pgid: u32) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{pgid}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(unix))]
    let _ = pgid;
}

/// Kill the session and every process it started. The session runs in its own process group, so one signal to the
/// group reaches the processes it started too, and none of them writes to the worktree after the timeout.
pub(crate) fn kill_session(child: &mut std::process::Child) {
    kill_group(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

/// The prompt of a session, its last argument.
pub fn prompt(brief_path: &Path) -> String {
    format!(
        "Read {} and do exactly what it says. The file that its agent_file field names tells you how to work.",
        brief_path.display()
    )
}

/// The command `program` with its arguments, in its own process group, started by a small shell that has `mark` in its
/// own arguments. The shell leads the group until the program ends. So the driver finds the group by its mark after a
/// crash, also when the program changes the name that `ps` shows for it. The exit code is that of the program, or 126 or
/// 127 when the shell cannot start it.
pub(crate) fn marked(mark: &str, command: &[String]) -> Command {
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "\"$@\"; exit $?", mark]).args(command).stdin(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd
}

/// The process groups that carry this mark. A session or a gate outlives a crash of the driver.
fn live_groups(mark: &str) -> Result<Vec<u32>, String> {
    let out = Command::new("ps")
        .args(["-A", "-ww", "-o", "pid=", "-o", "pgid=", "-o", "args="])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot run ps to look for a process of an earlier run: {e}"))?;
    if !out.status.success() {
        return Err("ps failed, so the driver cannot look for a process of an earlier run".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let leads = |line: &str| {
        let mut words = line.split_whitespace();
        let (pid, group): (u32, u32) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
        (pid == group && words.any(|w| w == mark)).then_some(group)
    };
    Ok(text.lines().filter_map(leads).collect())
}

/// Stop the session or the gate that an earlier run of the driver started with this mark, and wait until it is gone.
/// Returns whether there was one.
pub fn stop_marked(mark: &str) -> Result<bool, String> {
    let found = !live_groups(mark)?.is_empty();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let live = live_groups(mark)?;
        if live.is_empty() {
            return Ok(found);
        }
        if Instant::now() >= deadline {
            return Err(format!("a process of an earlier run does not stop: {live:?}"));
        }
        live.into_iter().for_each(kill_group);
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Run `command` in `worktree` with one more argument, the prompt "Read <brief path> and do exactly what it says. ...",
/// kill it after `timeout`, then read `<worktree>/<brief.result_file>`. A timeout gives TimedOut, a missing or
/// invalid result file gives NoValidResult, whatever the exit code. When `stop` becomes true, the driver kills the session,
/// and its result does not count.
///
/// Before the start, the driver removes a result file that is already at that path, so a file from an earlier run
/// never passes for this session's result. The session's output goes nowhere: the driver never reads it.
pub fn run_worker(
    command: &[String],
    worktree: &Path,
    brief_path: &Path,
    brief: &Brief,
    timeout: Duration,
    mark: &str,
    stop: &AtomicBool,
) -> WorkerEnd {
    let result_path = worktree.join(&brief.result_file);
    if !stays_inside(&brief.result_file) {
        return WorkerEnd::NoValidResult(vec![problem(
            &result_path,
            "the result file path must be relative to the worktree and stay inside it",
        )]);
    }
    if let Err(e) = fs::remove_file(&result_path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return WorkerEnd::NoValidResult(vec![problem(&result_path, format!("cannot remove an old result: {e}"))]);
        }
    }
    let Some(program) = command.first() else {
        return WorkerEnd::NoValidResult(vec![problem(worktree, "the worker command is empty")]);
    };
    let mut cmd = marked(mark, command);
    cmd.envs(brief.unit.iter().map(|unit| (UNIT, unit)));
    cmd.arg(prompt(brief_path)).current_dir(worktree).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            return WorkerEnd::NotStarted(problem(Path::new(program), format!("cannot start the session: {e}")));
        }
    };
    let deadline = Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                // The session ended. Kill what it left running in its group, so nothing it started edits the
                // worktree while the gates run or writes the result file after the driver read it.
                kill_group(child.id());
                break status.code();
            }
            Ok(None) if Instant::now() >= deadline => {
                kill_session(&mut child);
                return WorkerEnd::TimedOut;
            }
            Ok(None) if stop.load(Ordering::Relaxed) => {
                kill_session(&mut child);
                return WorkerEnd::NoValidResult(vec![problem(worktree, "the driver stopped the session")]);
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => {
                kill_session(&mut child);
                return WorkerEnd::NoValidResult(vec![problem(worktree, format!("cannot wait for the session: {e}"))]);
            }
        }
    };
    if matches!(code, Some(126 | 127)) && !result_path.exists() {
        return WorkerEnd::NotStarted(problem(Path::new(program), "cannot start the session"));
    }
    match read_result(&result_path) {
        Ok(result) => WorkerEnd::Result(result),
        Err(problems) => WorkerEnd::NoValidResult(problems),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controls(kind: &str) -> Vec<PathBuf> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls").join(kind);
        let mut cases: Vec<PathBuf> = fs::read_dir(&dir)
            .expect("the controls directory exists")
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_dir())
            .collect();
        cases.sort();
        cases
    }

    /// A control is a directory with `brief.json` and `expect`. Line 1 of `expect` is `accept` or `reject`; for
    /// `reject`, line 2 is text that a problem must contain. An accept control is also written through
    /// `write_brief`, so a check that refuses everything fails here.
    #[test]
    fn every_brief_control_behaves_as_expected() {
        let cases = controls("brief");
        let names: Vec<String> = cases.iter().map(|c| c.file_name().unwrap().to_str().unwrap().to_string()).collect();
        assert!(names.iter().any(|n| n.starts_with("accept")), "no positive control");
        assert!(names.contains(&"reject-unknown-field".to_string()), "no control with an extra field");
        for field in [
            "operation",
            "kind",
            "phase",
            "position",
            "agent-file",
            "inputs",
            "result-file",
            "result-schema",
            "budget-seconds",
        ] {
            assert!(names.contains(&format!("reject-missing-{field}")), "no control for a brief without '{field}'");
        }
        let out = std::env::temp_dir().join(format!("pdd-brief-controls-{}", std::process::id()));
        let mut failed = Vec::new();
        for case in &cases {
            let expect = fs::read_to_string(case.join("expect")).unwrap();
            let mut lines = expect.lines();
            let verdict = lines.next().unwrap().trim();
            let reason = lines.next().unwrap_or("").trim();
            let source = case.join("brief.json");
            let value: Value = serde_json::from_str(&fs::read_to_string(&source).unwrap()).unwrap();
            let result = check_brief(&value, &source);
            let ok = match (verdict, &result) {
                ("accept", Ok(b)) => write_brief(&out, b).is_ok(),
                ("reject", Err(problems)) => problems.iter().any(|p| p.reason.contains(reason)),
                _ => false,
            };
            if !ok {
                failed.push(format!("{}: expected {verdict} '{reason}', got {result:?}", case.display()));
            }
        }
        assert!(failed.is_empty(), "controls failed:\n{}", failed.join("\n"));
    }

    #[test]
    fn a_result_path_must_stay_inside_the_worktree() {
        assert!(stays_inside(".pdd/result.json"));
        assert!(stays_inside("result.json"));
        assert!(!stays_inside(""));
        assert!(!stays_inside("/tmp/result.json"));
        assert!(!stays_inside("../result.json"));
        assert!(!stays_inside("a/../../result.json"));
    }

    #[test]
    fn the_files_of_a_session_never_go_through_a_link_that_an_earlier_one_left() {
        let dir = crate::gates::TempDir::new("links").unwrap();
        let (work, outside) = (dir.path().join("work"), dir.path().join("outside"));
        fs::create_dir_all(work.join(".pdd")).unwrap();
        fs::write(&outside, "untouched").unwrap();
        for name in [BRIEF, AGENT_COPY, SCHEMA_COPY] {
            std::os::unix::fs::symlink(&outside, work.join(name)).unwrap();
        }
        let brief = Brief {
            operation: "op".into(),
            kind: "code".into(),
            phase: 1,
            unit: None,
            position: "implementer".into(),
            agent_file: AGENT_COPY.into(),
            task: "x".into(),
            inputs: vec![],
            outputs: vec!["a".into()],
            result_file: ".pdd/result.json".into(),
            result_schema: SCHEMA_COPY.into(),
            budget_seconds: 1,
            failure_log: None,
            answer: None,
            change: None,
            decided: vec![],
        };
        write_session_files(&work, &brief, b"work").unwrap();
        assert_eq!(fs::read_to_string(&outside).unwrap(), "untouched");
        assert_eq!(fs::read_to_string(work.join(AGENT_COPY)).unwrap(), "work");

        // The directory itself can be a link too.
        fs::remove_dir_all(work.join(".pdd")).unwrap();
        fs::create_dir(dir.path().join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("elsewhere"), work.join(".pdd")).unwrap();
        write_session_files(&work, &brief, b"work").unwrap();
        assert_eq!(fs::read_dir(dir.path().join("elsewhere")).unwrap().count(), 0);
    }
}
