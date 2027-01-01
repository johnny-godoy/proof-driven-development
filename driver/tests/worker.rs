//! Worker sessions, worktrees and the result file (proposal 0009, step 2), with a stub in place of `claude`.
//!
//! The stub `fixtures/worker/stub_claude.sh` takes a mode and the prompt, reads the brief that the prompt names, and
//! writes a result file as the mode says. It also prints prose, which the driver must never read. The tests sample the
//! driver's duties: the result file is the only input, the exit code does not count, a timeout kills the session, and
//! the phase is in the worktree's path and branch. Each test makes its own git repository under Cargo's temporary
//! directory.

use pdd_core::machine::spec::Event;
use pdd_driver::worker::{create_worktree, event_of, read_result, run_worker, write_brief, Brief, WorkerEnd};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=pdd test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// A fresh git repository with one commit.
fn fresh_repo(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("worker").join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("README.md"), "test\n").unwrap();
    git(&dir, &["add", "README.md"]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    dir
}

fn brief(phase: u32) -> Brief {
    Brief {
        operation: "op-7".into(),
        kind: "code".into(),
        phase,
        unit: None,
        position: "implementer".into(),
        agent_file: ".claude/agents/implementer.md".into(),
        task: "Make example() return the sum.".into(),
        inputs: vec!["statements/example.md".into()],
        outputs: vec!["core/src/example.rs".into()],
        answer: None,
        change: None,
        decided: vec![],
        result_file: ".pdd/result.json".into(),
        result_schema: ".pdd/schemas/result.schema.json".into(),
        budget_seconds: 60,
        failure_log: None,
    }
}

fn stub(mode: &str) -> Vec<String> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/worker/stub_claude.sh");
    vec!["sh".into(), script.display().to_string(), mode.into()]
}

/// Make a repository and a worktree for phase 1, write the brief, run the stub in `mode`, and return how it ended.
fn run(name: &str, mode: &str, timeout: Duration) -> (WorkerEnd, PathBuf) {
    let repo = fresh_repo(name);
    let b = brief(1);
    let wt = create_worktree(&repo, &b.operation, b.phase, "HEAD").unwrap();
    let brief_path = write_brief(&wt, &b).unwrap();
    (run_worker(&stub(mode), &wt, &brief_path, &b, timeout, "test-mark", &AtomicBool::new(false)), wt)
}

const LONG: Duration = Duration::from_secs(30);

#[test]
fn a_valid_result_is_a_result_file_written_with_a_valid_schema() {
    let (end, _) = run("valid", "done", LONG);
    let WorkerEnd::Result(r) = &end else { panic!("expected a result, got {end:?}") };
    assert_eq!(r.status, "done");
    assert_eq!(r.outputs, vec!["core/src/example.rs"]);
    assert!(matches!(event_of(&end), (Event::ResultFileWritten, true)));
}

#[test]
fn a_need_info_status_is_a_need_info_event() {
    let (end, _) = run("need-info-status", "need-info-status", LONG);
    assert!(matches!(end, WorkerEnd::Result(_)), "got {end:?}");
    assert!(matches!(event_of(&end), (Event::NeedInfo, true)));
}

#[test]
fn a_need_info_event_in_a_done_result_is_a_need_info_event() {
    let (end, _) = run("need-info-event", "need-info-event", LONG);
    let WorkerEnd::Result(r) = &end else { panic!("expected a result, got {end:?}") };
    assert_eq!(r.status, "done");
    assert!(matches!(event_of(&end), (Event::NeedInfo, true)));
}

#[test]
fn a_missing_result_file_is_no_valid_result() {
    let (end, _) = run("missing", "none", LONG);
    let WorkerEnd::NoValidResult(p) = &end else { panic!("expected no valid result, got {end:?}") };
    assert!(p.iter().any(|p| p.reason.contains("cannot read")), "got {p:?}");
    assert!(matches!(event_of(&end), (Event::ResultFileWritten, false)));
}

#[test]
fn a_result_file_that_fails_its_schema_is_no_valid_result() {
    let (end, _) = run("invalid", "invalid", LONG);
    let WorkerEnd::NoValidResult(p) = &end else { panic!("expected no valid result, got {end:?}") };
    assert!(p.iter().any(|p| p.reason.contains("\"outputs\" is a required property")), "got {p:?}");
    assert!(matches!(event_of(&end), (Event::ResultFileWritten, false)));
}

#[test]
fn a_result_file_in_prose_is_no_valid_result() {
    let (end, _) = run("not-json", "not-json", LONG);
    let WorkerEnd::NoValidResult(p) = &end else { panic!("expected no valid result, got {end:?}") };
    assert!(p.iter().any(|p| p.reason.contains("not valid JSON")), "got {p:?}");
}

#[test]
fn a_result_file_in_the_wrong_place_is_no_valid_result() {
    let (end, wt) = run("wrong-place", "wrong-place", LONG);
    assert!(wt.join("elsewhere/result.json").is_file(), "the stub wrote its file elsewhere");
    assert!(matches!(end, WorkerEnd::NoValidResult(_)), "got {end:?}");
    assert!(matches!(event_of(&end), (Event::ResultFileWritten, false)));
}

#[test]
fn a_session_past_its_timeout_is_timed_out_and_killed() {
    let start = Instant::now();
    let (end, wt) = run("timeout", "slow", Duration::from_millis(300));
    assert!(start.elapsed() < Duration::from_secs(4), "the driver waited for the session instead of killing it");
    assert!(matches!(end, WorkerEnd::TimedOut), "got {end:?}");
    assert!(matches!(event_of(&end), (Event::TimeoutOrBudgetSpent, false)));
    assert!(!wt.join(".pdd/result.json").exists());
}

#[test]
fn a_timeout_kills_the_processes_that_the_session_started() {
    let (end, wt) = run("timeout-child", "slow-child", Duration::from_millis(300));
    assert!(matches!(end, WorkerEnd::TimedOut), "got {end:?}");
    // The child of the session would write the result file one second after the start.
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!wt.join(".pdd/result.json").exists(), "a process of the killed session wrote to the worktree");
}

#[test]
fn a_process_left_running_by_a_session_that_ended_is_killed() {
    let (end, wt) = run("leaves-child", "leaves-child", LONG);
    assert!(matches!(end, WorkerEnd::Result(_)), "got {end:?}");
    // The child would write late.txt one second after the session ended, while the gates run.
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!wt.join("late.txt").exists(), "a process left by the session wrote to the worktree");
}

#[test]
fn a_failed_status_goes_to_the_orchestrator_not_to_the_gates() {
    let (end, _) = run("failed", "failed", LONG);
    assert!(matches!(event_of(&end), (Event::NeedInfo, true)));
}

#[test]
fn a_listed_deviation_goes_to_the_orchestrator_not_to_the_gates() {
    let (end, _) = run("deviation", "deviation", LONG);
    assert!(matches!(event_of(&end), (Event::NeedInfo, true)));
}

#[test]
fn a_non_zero_exit_with_a_valid_result_is_still_a_result() {
    let (end, _) = run("exit-nonzero", "exit-nonzero", LONG);
    assert!(matches!(end, WorkerEnd::Result(_)), "got {end:?}");
    assert!(matches!(event_of(&end), (Event::ResultFileWritten, true)));
}

#[test]
fn an_old_result_file_never_passes_for_the_new_session() {
    let repo = fresh_repo("old-result");
    let b = brief(1);
    let wt = create_worktree(&repo, &b.operation, b.phase, "HEAD").unwrap();
    let brief_path = write_brief(&wt, &b).unwrap();
    assert!(matches!(
        run_worker(&stub("done"), &wt, &brief_path, &b, LONG, "test-mark", &AtomicBool::new(false)),
        WorkerEnd::Result(_)
    ));
    let end = run_worker(&stub("none"), &wt, &brief_path, &b, LONG, "test-mark", &AtomicBool::new(false));
    assert!(matches!(end, WorkerEnd::NoValidResult(_)), "got {end:?}");
}

#[test]
fn a_result_path_outside_the_worktree_is_no_valid_result() {
    let repo = fresh_repo("outside");
    let mut b = brief(1);
    b.result_file = "../result.json".into();
    let wt = create_worktree(&repo, &b.operation, b.phase, "HEAD").unwrap();
    let brief_path = write_brief(&wt, &b).unwrap();
    let end = run_worker(&stub("done"), &wt, &brief_path, &b, LONG, "test-mark", &AtomicBool::new(false));
    let WorkerEnd::NoValidResult(p) = &end else { panic!("expected no valid result, got {end:?}") };
    assert!(p.iter().any(|p| p.reason.contains("stay inside")), "got {p:?}");
}

#[test]
fn a_command_that_cannot_start_is_no_session() {
    let repo = fresh_repo("no-program");
    let b = brief(1);
    let wt = create_worktree(&repo, &b.operation, b.phase, "HEAD").unwrap();
    let brief_path = write_brief(&wt, &b).unwrap();
    let end = run_worker(
        &["/nonexistent/claude".to_string()],
        &wt,
        &brief_path,
        &b,
        LONG,
        "test-mark",
        &AtomicBool::new(false),
    );
    assert!(matches!(end, WorkerEnd::NotStarted(_)), "got {end:?}");
}

#[test]
fn each_phase_gets_its_own_worktree_path_and_branch() {
    let repo = fresh_repo("phases");
    let wt0 = create_worktree(&repo, "op-7", 0, "HEAD").unwrap();
    let wt1 = create_worktree(&repo, "op-7", 1, "HEAD").unwrap();
    assert_eq!(wt0, repo.join(".pdd/work/op-7-0"));
    assert_eq!(wt1, repo.join(".pdd/work/op-7-1"));
    assert_eq!(git(&wt0, &["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "pdd/op-7/0");
    assert_eq!(git(&wt1, &["rev-parse", "--abbrev-ref", "HEAD"]).trim(), "pdd/op-7/1");
    let head = git(&repo, &["rev-parse", "HEAD"]);
    assert_eq!(git(&wt0, &["rev-parse", "HEAD"]), head, "a worktree starts at HEAD");
    assert!(create_worktree(&repo, "op-7", 1, "HEAD").is_err(), "a phase's worktree is made once");
}

#[test]
fn a_brief_that_fails_its_schema_is_not_written() {
    let repo = fresh_repo("bad-brief");
    let wt = create_worktree(&repo, "op-7", 1, "HEAD").unwrap();
    let mut b = brief(1);
    b.position = String::new();
    let p = write_brief(&wt, &b).unwrap_err();
    assert!(p.iter().any(|p| p.reason.contains("schema:") && p.reason.contains("/position")), "got {p:?}");
    assert!(!wt.join(".pdd/brief.json").exists());
}

#[test]
fn the_brief_is_written_where_the_prompt_names_it_and_reads_back() {
    let repo = fresh_repo("brief-path");
    let wt = create_worktree(&repo, "op-7", 2, "HEAD").unwrap();
    let mut b = brief(2);
    b.failure_log = Some("gate verify failed".into());
    let path = write_brief(&wt, &b).unwrap();
    assert_eq!(path, wt.join(".pdd/brief.json"));
    let back: Brief = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(back.phase, 2);
    assert_eq!(back.failure_log.as_deref(), Some("gate verify failed"));
}

fn result_controls() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls/result");
    let mut cases: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("the controls directory exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    cases.sort();
    cases
}

/// A control is a directory with `result.json` and `expect`. Line 1 of `expect` is `accept` or `reject`; for
/// `reject`, line 2 is text that a problem must contain, so the control fails for the intended reason.
#[test]
fn every_result_control_behaves_as_expected() {
    let cases = result_controls();
    let names: Vec<String> = cases.iter().map(|c| c.file_name().unwrap().to_str().unwrap().to_string()).collect();
    assert!(names.iter().any(|n| n.starts_with("accept")), "no positive control");
    assert!(names.contains(&"reject-unknown-field".to_string()), "no control with an extra field");
    for field in ["status", "outputs", "events", "notes", "concerns", "deviations", "findings", "open-questions"] {
        assert!(names.contains(&format!("reject-missing-{field}")), "no control for a result without '{field}'");
    }
    let mut failed = Vec::new();
    for case in &cases {
        let expect = fs::read_to_string(case.join("expect")).unwrap();
        let mut lines = expect.lines();
        let verdict = lines.next().unwrap().trim();
        let reason = lines.next().unwrap_or("").trim();
        let result = read_result(&case.join("result.json"));
        let ok = match (verdict, &result) {
            ("accept", Ok(_)) => true,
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
fn the_worker_table_has_defaults_and_reads_a_set_value() {
    let repo = fresh_repo("config-default");
    fs::write(repo.join("pdd.toml"), "").unwrap();
    let w = pdd_driver::config::load(&repo).unwrap().project.worker;
    assert_eq!(w.command, vec!["claude", "-p", "--output-format", "json"]);
    assert_eq!(w.timeout_seconds, 3600);
    fs::write(repo.join("pdd.toml"), "[worker]\ncommand = [\"my-claude\"]\ntimeout_seconds = 60\n").unwrap();
    let w = pdd_driver::config::load(&repo).unwrap().project.worker;
    assert_eq!(w.command, vec!["my-claude"]);
    assert_eq!(w.timeout_seconds, 60);
}
