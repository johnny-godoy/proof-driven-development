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
    fs::write(dir.join(".gitignore"), "plan/*\n!plan/operations/\n.pdd/work/\n").unwrap();
    write_operation(&dir, "code");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "fixture"]);
    dir
}

fn write_operation(dir: &Path, kind: &str) {
    fs::create_dir_all(dir.join("plan/operations")).unwrap();
    fs::write(
        dir.join("plan/operations/op1.toml"),
        format!(
            "id = \"op1\"\nkind = \"{kind}\"\nposition = \"implementer\"\ntask = \"Write yes in answer.txt.\"\n\
             inputs = [\"pdd.toml\"]\noutputs = [\"answer.txt\"]\n"
        ),
    )
    .unwrap();
}

fn settings(mode: &str, worker_timeout: Duration) -> Settings {
    let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/operation/stub-claude.sh");
    Settings {
        worker_command: vec!["sh".into(), stub.display().to_string(), mode.into()],
        worker_timeout,
        gate_timeout: Duration::from_secs(10),
        model: "stub".into(),
    }
}

fn run(dir: &Path, mode: &str) -> RunEnd {
    let config = load(dir).expect("the fixture's files pass their schemas");
    run_operation(dir, &config, "op1", &settings(mode, Duration::from_secs(10))).unwrap()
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

fn pending(dir: &Path) -> Vec<serde_json::Value> {
    fs::read_to_string(dir.join("plan/pending.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[test]
fn a_passing_attempt_blocks_for_the_owners_review_after_four_phases() {
    let dir = repo("pass", 1);
    let end = run(&dir, "pass");
    // No reviewer ran, so the core makes passing gates an error: the owner reviews the branch (H1).
    assert_eq!(end, RunEnd::Blocked { phase: 4 });
    let r = load_record(&dir, "op1").unwrap().unwrap();
    assert_eq!((r.state.as_str(), r.phase, r.retries_left, r.blocks), ("Blocked", 4, 1, 1));
    let p = pending(&dir);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0]["event"], "AllGatesPass");
    assert!(p[0]["why"].as_str().unwrap().contains("no reviewer ran"));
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
fn the_branch_holds_a_commit_of_what_the_gates_ran_on_without_the_brief() {
    let dir = repo("branch", 1);
    run(&dir, "pass");
    let out = Command::new("git").args(["show", "--name-only", "--format=%s", "pdd/op1/2"]).current_dir(&dir).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("pdd: op1, phase 3"), "{text}");
    assert!(text.contains("answer.txt"), "{text}");
    assert!(!text.contains(".pdd/"), "{text}");
}

#[test]
fn a_failed_gate_with_a_retry_left_starts_a_new_session_with_the_failure_log() {
    let dir = repo("retry", 1);
    let end = run(&dir, "fail-then-pass");
    assert_eq!(end, RunEnd::Blocked { phase: 7 });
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
    assert_eq!((v["event"].as_str(), v["phase"].as_u64()), (Some("GateFails"), Some(4)));
    assert!(v["why"].as_str().unwrap().contains("has-answer: fail"), "{v}");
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
    let end = run_operation(&dir, &config, "op1", &settings("sleep", Duration::from_millis(300))).unwrap();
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
    fs::remove_file(dir.join("plan/pending.jsonl")).unwrap();
    assert_eq!(run(&dir, "pass"), RunEnd::Blocked { phase: 4 });
    assert_eq!(receipts(&dir), ["has-answer pass", "has-answer pass"]);
}

#[test]
fn a_record_of_another_kind_is_refused() {
    let dir = repo("other-kind", 1);
    run(&dir, "pass");
    write_operation(&dir, "proof");
    git(&dir, &["commit", "-qam", "another kind"]);
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("of the kind 'code'"), "{err}");
}

#[test]
fn an_operation_file_that_is_not_committed_does_not_count() {
    let dir = repo("not-committed", 1);
    fs::copy(dir.join("plan/operations/op1.toml"), dir.join("plan/operations/op2.toml")).unwrap();
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op2", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("not in the commit HEAD"), "{err}");
    assert!(load_record(&dir, "op2").unwrap().is_none());
}

#[test]
fn the_brief_holds_the_task_and_the_outputs_of_the_operation_file() {
    let dir = repo("brief-task", 1);
    run(&dir, "pass");
    let text = fs::read_to_string(dir.join(".pdd/work/op1-2/.pdd/brief.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["task"], "Write yes in answer.txt.");
    assert_eq!(v["outputs"], serde_json::json!(["answer.txt"]));
    assert_eq!(v["inputs"], serde_json::json!(["pdd.toml"]));
    assert_eq!(v["agent_file"], ".claude/agents/implementer.md");
}

#[test]
fn a_session_that_deletes_its_git_file_never_commits_in_the_main_checkout() {
    let dir = repo("no-git-file", 1);
    let config = load(&dir).unwrap();
    let mut s = settings("pass", Duration::from_secs(10));
    let stub = s.worker_command[1].clone();
    s.worker_command = vec!["sh".into(), "-c".into(), format!("rm .git; sh {stub} pass \"$0\"")];
    let head = |d: &Path| Command::new("git").args(["log", "--format=%H"]).current_dir(d).output().unwrap().stdout;
    let before = head(&dir);
    let err = run_operation(&dir, &config, "op1", &s).unwrap_err();
    assert!(err.contains("no longer a git worktree"), "{err}");
    assert_eq!(head(&dir), before);
}

#[test]
fn a_retry_budget_above_the_machine_counter_is_refused_before_any_session() {
    let dir = repo("budget", 300);
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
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

#[test]
fn a_crash_between_the_block_and_its_pending_entry_writes_the_entry_on_restart() {
    let dir = repo("lost-pending", 0);
    run(&dir, "fail");
    // As if the driver had died after storing the Blocked record and before writing the entry.
    fs::remove_file(dir.join("plan/pending.jsonl")).unwrap();
    assert_eq!(run(&dir, "fail"), RunEnd::Blocked { phase: 4 });
    assert_eq!(pending(&dir).len(), 1);
    // And a further run does not write it twice.
    run(&dir, "fail");
    assert_eq!(pending(&dir).len(), 1);
}

#[test]
fn a_changed_log_stops_the_driver_at_start() {
    let dir = repo("changed-log", 0);
    run(&dir, "fail");
    let path = dir.join("plan/events.jsonl");
    let text = fs::read_to_string(&path).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    lines.remove(1);
    fs::write(&path, lines.join("\n") + "\n").unwrap();
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("does not verify") || err.contains("events.jsonl"), "{err}");
}

#[test]
fn a_second_driver_is_refused_while_the_lock_is_held() {
    let dir = repo("lock", 1);
    fs::create_dir_all(dir.join("plan")).unwrap();
    fs::write(dir.join("plan/lock"), "").unwrap();
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("another driver runs"), "{err}");
    assert!(load_record(&dir, "op1").unwrap().is_none());
}

#[test]
fn a_session_that_writes_the_drivers_state_blocks() {
    let dir = repo("writes-plan", 1);
    let end = run(&dir, "writes-plan");
    assert_eq!(end, RunEnd::Blocked { phase: 3 });
    assert!(receipts(&dir).is_empty());
    assert!(pending(&dir)[0]["why"].as_str().unwrap().contains("outside its worktree"));
}

#[test]
fn an_operation_id_that_leaves_the_plan_directory_is_refused() {
    let dir = repo("bad-id", 1);
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "../x", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("letters, digits"), "{err}");
}

#[test]
fn the_core_refuses_a_step_at_the_largest_phase_number() {
    let dir = repo("max-phase", 1);
    fs::create_dir_all(dir.join("plan/ops")).unwrap();
    let record = serde_json::json!({
        "operation": "op1", "kind": "code", "state": "Planned", "retries_left": 1, "blocks": 0,
        "phase": u32::MAX, "failure_log": null, "worktree": null, "base": null, "pending": null,
    });
    fs::write(dir.join("plan/ops/op1.json"), record.to_string()).unwrap();
    match run(&dir, "pass") {
        RunEnd::Stopped(why) => assert!(why.contains("no next phase number"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(load_record(&dir, "op1").unwrap().unwrap().state, "Planned");
}

/// Run a session whose stub does `script` in the worktree and then writes a valid result.
fn run_script(dir: &Path, script: &str) -> RunEnd {
    let config = load(dir).unwrap();
    let mut s = settings("pass", Duration::from_secs(10));
    let stub = s.worker_command[1].clone();
    s.worker_command = vec!["sh".into(), "-c".into(), format!("{script}\nsh {stub} pass \"$0\"")];
    run_operation(dir, &config, "op1", &s).unwrap()
}

#[test]
fn a_session_that_changes_the_shared_git_configuration_or_hooks_blocks() {
    for (name, script) in [
        ("git-config", "git config core.fsmonitor /bin/true"),
        ("git-hook", "echo exit 0 > ../../../.git/hooks/post-checkout"),
        ("git-info", "mkdir -p ../../../.git/info; echo '* filter=x' >> ../../../.git/info/attributes"),
    ] {
        let dir = repo(name, 1);
        assert_eq!(run_script(&dir, script), RunEnd::Blocked { phase: 3 }, "{name}");
        assert!(receipts(&dir).is_empty(), "{name}: no gate ran");
        assert!(pending(&dir)[0]["why"].as_str().unwrap().contains("git configuration"), "{name}");
    }
}

#[test]
fn a_session_that_changes_the_gates_and_controls_on_its_branch_changes_nothing() {
    let dir = repo("own-gates", 0);
    let config = load(&dir).unwrap();
    let mut s = settings("fail", Duration::from_secs(10));
    let stub = s.worker_command[1].clone();
    let script = format!("echo yes > .pdd/controls/has-answer/no-answer/answer.txt; rm .pdd/gates/*; sh {stub} fail \"$0\"");
    s.worker_command = vec!["sh".into(), "-c".into(), script];
    assert_eq!(run_operation(&dir, &config, "op1", &s).unwrap(), RunEnd::Blocked { phase: 4 });
    assert_eq!(receipts(&dir), ["has-answer fail"]);
    let log = load_record(&dir, "op1").unwrap().unwrap().failure_log.unwrap();
    assert!(!log.contains("broken"), "the control still comes from the base commit: {log}");
}

#[test]
fn the_command_run_in_the_repository_itself_gives_the_session_paths_that_it_can_open() {
    let dir = repo("relative", 1);
    let stub = settings("pass", Duration::ZERO).worker_command;
    let text = fs::read_to_string(dir.join("pdd.toml")).unwrap();
    fs::write(dir.join("pdd.toml"), format!("{text}[worker]\ncommand = {stub:?}\n")).unwrap();
    // `pdd run op1` uses the repository path ".".
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(["run", "op1"]).current_dir(&dir).output().unwrap();
    assert_eq!(pending(&dir)[0]["event"], "AllGatesPass", "{}", String::from_utf8_lossy(&out.stdout));
}
