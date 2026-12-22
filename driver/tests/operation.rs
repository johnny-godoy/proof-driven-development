//! The operation loop with a stub in place of `claude` (proposal 0009, part 5): each test builds a small git
//! repository with one gate, runs one operation through the verified core, and reads back the stored record, the log
//! and the pending blocks.
//!
//! The gate `has-answer` passes when the candidate's `answer.txt` holds "yes". Its negative control holds "no". The
//! stub writes `answer.txt` and the result file as its mode says (`fixtures/operation/stub-claude.sh`).

use pdd_driver::config::load;
use pdd_driver::operation::{load_record, run_operation, RunEnd, Settings};
use pdd_driver::receipts::{read_log, verify_log};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

/// A fresh repository for one test, with `retries` retries for the kind `code`.
fn repo(test: &str, retries: u32) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdd-operation-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".pdd/gates")).unwrap();
    fs::create_dir_all(dir.join(".pdd/controls/has-answer/no-answer")).unwrap();
    fs::write(dir.join("pdd.toml"), format!("[budgets.retries]\ncode = {retries}\n")).unwrap();
    fs::write(
        dir.join(".pdd/gates/has-answer.toml"),
        "name = \"has-answer\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"grep -qx yes answer.txt\"]\ninputs = [\"answer.txt\"]\n\
         negative_controls = [\"no-answer\"]\n",
    )
    .unwrap();
    fs::write(dir.join(".pdd/controls/has-answer/no-answer/answer.txt"), "no\n").unwrap();
    fs::write(dir.join(".gitignore"), "plan/\n.pdd/work/\n").unwrap();
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "fixture"]);
    dir
}

fn settings(mode: &str, worker_timeout: Duration) -> Settings {
    let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/operation/stub-claude.sh");
    Settings {
        worker_command: vec!["sh".into(), stub.display().to_string(), mode.into()],
        worker_timeout,
        gate_timeout: Duration::from_secs(10),
        position: "implementer".into(),
        agent_file: "prompts/loop/implementer.md".into(),
        inputs: vec![],
        model: "stub".into(),
    }
}

fn run(dir: &Path, mode: &str) -> RunEnd {
    let config = load(dir).expect("the fixture's files pass their schemas");
    run_operation(dir, &config, "op1", "code", &settings(mode, Duration::from_secs(10))).unwrap()
}

/// The `event` and `outcome` of each event entry of the log, in order; receipts are left out.
fn events(dir: &Path) -> Vec<String> {
    let log = read_log(&dir.join("plan/events.jsonl")).unwrap();
    log.entries
        .iter()
        .map(|e| serde_json::from_slice::<serde_json::Value>(&e.content).unwrap())
        .filter(|v| v["type"] == "event")
        .map(|v| format!("{} {} {}", v["event"].as_str().unwrap(), v["outcome"].as_str().unwrap(), v["tag"]))
        .collect()
}

fn receipts(dir: &Path) -> Vec<String> {
    let log = read_log(&dir.join("plan/events.jsonl")).unwrap();
    log.entries
        .iter()
        .map(|e| serde_json::from_slice::<serde_json::Value>(&e.content).unwrap())
        .filter(|v| v.get("gate").is_some())
        .map(|v| format!("{} {}", v["gate"].as_str().unwrap(), v["result"].as_str().unwrap()))
        .collect()
}

#[test]
fn a_passing_attempt_goes_from_planned_to_done_through_four_phases() {
    let dir = repo("pass", 1);
    let end = run(&dir, "pass");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    let r = load_record(&dir, "op1").unwrap().unwrap();
    assert_eq!((r.state.as_str(), r.phase, r.retries_left), ("Done", 4, 1));
    // Each event carries the phase that was live when it was made, and each acting step opens the next one.
    assert_eq!(
        events(&dir),
        ["PredecessorFinished stepped 0", "SlotAssigned stepped 1", "ResultFileWritten stepped 2", "AllGatesPass stepped 3"]
    );
    assert_eq!(receipts(&dir), ["has-answer pass"]);
    assert_eq!(verify_log(&dir.join("plan/events.jsonl")).unwrap(), true);
}

#[test]
fn the_worktree_of_each_session_names_its_phase() {
    let dir = repo("worktree", 1);
    run(&dir, "pass");
    let r = load_record(&dir, "op1").unwrap().unwrap();
    assert!(r.worktree.unwrap().ends_with(".pdd/work/op1-2"));
}

#[test]
fn a_failed_gate_with_a_retry_left_starts_a_new_session_with_the_failure_log() {
    let dir = repo("retry", 1);
    let end = run(&dir, "fail-then-pass");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    let r = load_record(&dir, "op1").unwrap().unwrap();
    assert_eq!((r.phase, r.retries_left), (7, 0));
    assert_eq!(receipts(&dir), ["has-answer fail", "has-answer pass"]);
    // The second session ran in the worktree of its own phase.
    assert!(r.worktree.unwrap().ends_with(".pdd/work/op1-5"));
}

#[test]
fn a_failed_gate_with_no_retry_left_blocks_and_writes_the_pending_entry() {
    let dir = repo("no-retry", 0);
    let end = run(&dir, "fail");
    assert_eq!(end, RunEnd::Blocked { phase: 4 });
    let pending = fs::read_to_string(dir.join("plan/pending.jsonl")).unwrap();
    let v: serde_json::Value = serde_json::from_str(pending.trim()).unwrap();
    assert_eq!((v["event"].as_str(), v["route"].as_str(), v["phase"].as_u64()), (Some("GateFails"), Some("RouteEventAndAskForSplit"), Some(4)));
}

#[test]
fn a_need_info_result_blocks_before_any_gate_runs() {
    let dir = repo("need-info", 1);
    assert_eq!(run(&dir, "need-info"), RunEnd::Blocked { phase: 3 });
    assert!(receipts(&dir).is_empty());
    assert_eq!(events(&dir).last().unwrap(), "NeedInfo stepped 2");
}

#[test]
fn an_invalid_result_file_is_an_error_that_blocks() {
    let dir = repo("invalid", 1);
    assert_eq!(run(&dir, "invalid"), RunEnd::Blocked { phase: 3 });
    assert_eq!(events(&dir).last().unwrap(), "ResultFileWritten stepped 2");
    let r = load_record(&dir, "op1").unwrap().unwrap();
    assert_eq!((r.state.as_str(), r.blocks), ("Blocked", 1));
}

#[test]
fn a_session_past_its_timeout_blocks_and_keeps_its_worktree() {
    let dir = repo("timeout", 1);
    let config = load(&dir).unwrap();
    let end = run_operation(&dir, &config, "op1", "code", &settings("sleep", Duration::from_millis(300))).unwrap();
    assert_eq!(end, RunEnd::Blocked { phase: 3 });
    let pending = fs::read_to_string(dir.join("plan/pending.jsonl")).unwrap();
    assert!(pending.contains("StopSessionKeepWorktreeAndRoute"));
    assert!(dir.join(".pdd/work/op1-2").is_dir());
}

#[test]
fn a_blocked_operation_stays_blocked_on_the_next_run() {
    let dir = repo("stays-blocked", 0);
    run(&dir, "fail");
    let before = events(&dir).len();
    assert_eq!(run(&dir, "pass"), RunEnd::Blocked { phase: 4 });
    assert_eq!(events(&dir).len(), before, "a blocked operation waits for the owner; no event is made");
}

#[test]
fn a_run_stopped_in_gating_runs_the_gates_again_on_restart() {
    let dir = repo("restart", 1);
    run(&dir, "pass");
    // Put the stored record back to Gating in phase 3, as if the driver had crashed while the gates ran.
    let path = dir.join("plan/ops/op1.json");
    let mut r: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    r["state"] = "Gating".into();
    r["phase"] = 3.into();
    fs::write(&path, r.to_string()).unwrap();
    assert!(matches!(run(&dir, "pass"), RunEnd::Done { .. }));
    assert_eq!(receipts(&dir), ["has-answer pass", "has-answer pass"]);
}

#[test]
fn a_record_of_another_kind_is_refused() {
    let dir = repo("other-kind", 1);
    run(&dir, "pass");
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", "proof", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("of the kind 'code'"), "{err}");
}

#[test]
fn a_retry_budget_above_the_machine_counter_is_refused_before_any_session() {
    let dir = repo("budget", 300);
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", "code", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("more than the machine's 255"), "{err}");
    assert!(!dir.join("plan/ops/op1.json").exists());
}

#[test]
fn a_late_event_from_an_older_phase_is_dropped_and_logged_and_changes_nothing() {
    use pdd_core::machine::spec::{Event, Facts};
    use pdd_driver::operation::{deliver, Stepped};
    let dir = repo("late", 0);
    run(&dir, "fail");
    let mut r = load_record(&dir, "op1").unwrap().unwrap();
    let before = r.clone();
    // An "all gates pass" of the session's phase 3 arrives after the block opened phase 4.
    let f = Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: false };
    let out = deliver(&dir, &mut r, 3, Event::AllGatesPass, f).unwrap();
    assert!(matches!(out, Stepped::Dropped));
    assert_eq!(r, before);
    assert_eq!(load_record(&dir, "op1").unwrap().unwrap(), before);
    assert_eq!(events(&dir).last().unwrap(), "AllGatesPass dropped 3");
}

#[test]
fn an_event_from_a_phase_never_given_is_refused_and_changes_nothing() {
    use pdd_core::events::spec::Refusal;
    use pdd_core::machine::spec::{Event, Facts};
    use pdd_driver::operation::{deliver, Stepped};
    let dir = repo("future", 0);
    run(&dir, "fail");
    let mut r = load_record(&dir, "op1").unwrap().unwrap();
    let before = r.clone();
    let f = Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true };
    let out = deliver(&dir, &mut r, 9, Event::AnswerOrRepairApplied, f).unwrap();
    assert!(matches!(out, Stepped::Refused(Refusal::PhaseNeverGiven)));
    assert_eq!(load_record(&dir, "op1").unwrap().unwrap(), before);
    assert_eq!(events(&dir).last().unwrap(), "AnswerOrRepairApplied refused 9");
}
