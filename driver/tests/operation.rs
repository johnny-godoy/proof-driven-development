//! The operation loop with a stub in place of `claude` (proposal 0009, part 5): each test builds a small git
//! repository with one gate, runs one operation through the verified core, and reads back the stored record, the log
//! and the pending blocks.
//!
//! The gate `has-answer` passes when the candidate's `answer.txt` holds "yes". Its negative control holds "no". The
//! stub is also the reviewer. It writes `answer.txt` and the result file as its mode says (`fixtures/operation/stub-claude.sh`).

use pdd_driver::config::{load, Place};
use pdd_driver::operation::{load_record, RunEnd, Settings};
use pdd_driver::own_writes::OwnWrites;
use pdd_driver::receipts::{append_record, read_log, verify_log};
use pdd_driver::run::run_operation;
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
    fs::write(
        dir.join("pdd.toml"),
        format!(
        "[budgets.retries]\ncode = {retries}\n[humans.owner]\ntime_zone = \"UTC\"\n[review]\nmax_deferral_days = 30\n"
    ),
    )
    .unwrap();
    fs::write(
        dir.join(".pdd/gates/has-answer.toml"),
        "name = \"has-answer\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"grep -qx yes answer.txt\"]\ninputs = [\"answer.txt\"]\n\
         negative_controls = [\"no-answer\"]\n",
    )
    .unwrap();
    fs::write(dir.join(".pdd/controls/has-answer/no-answer/answer.txt"), "no\n").unwrap();
    fs::create_dir_all(dir.join(".claude/agents")).unwrap();
    fs::write(dir.join(".claude/agents/reviewer.md"), "You are the reviewer.\n").unwrap();
    fs::write(dir.join(".claude/agents/implementer.md"), "You are the implementer.\n").unwrap();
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
             inputs = [\"pdd.toml\"]\noutputs = [\"answer.txt\", \"log.txt\", \"docs/\"]\n"
        ),
    )
    .unwrap();
}

fn settings(mode: &str, worker_timeout: Duration) -> Settings {
    let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/operation/stub-claude.sh");
    Settings {
        worker_command: vec!["sh".into(), stub.display().to_string(), mode.into()],
        worker_timeout,
        place: Place::Here,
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
fn a_passing_attempt_with_a_clean_review_is_done_after_four_phases() {
    let dir = repo("pass", 1);
    let end = run(&dir, "pass");
    let r = load_record(&dir, "op1").unwrap().unwrap();
    assert_eq!(end, RunEnd::Done { commit: r.last_commit.clone(), no_reviewer: None });
    assert_eq!((r.state.as_str(), r.phase, r.retries_left, r.blocks), ("Done", 4, 1, 0));
    assert!(pending(&dir).is_empty());
    // Each event carries the phase that was live when it was made, and each acting step opens the next one.
    assert_eq!(
        events(&dir),
        [
            "PredecessorFinished stepped 0",
            "SlotAssigned stepped 1",
            "ResultFileWritten stepped 2",
            "AllGatesPass stepped 3"
        ]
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
    let out = Command::new("git")
        .args(["show", "--name-only", "--format=%s", "pdd/op1/2"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("pdd: op1, phase 2"), "{text}");
    assert!(text.contains("answer.txt"), "{text}");
    assert!(!text.contains(".pdd/"), "{text}");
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

/// The `failure_log` of the brief that the session of `phase` got.
fn brief_log(dir: &Path, phase: u32) -> Option<String> {
    let brief = fs::read_to_string(dir.join(format!(".pdd/work/op1-{phase}/.pdd/brief.json"))).unwrap();
    let v: serde_json::Value = serde_json::from_str(&brief).unwrap();
    v.get("failure_log").map(|l| l.as_str().unwrap().to_string())
}

#[test]
fn each_retry_reads_the_logs_of_all_earlier_attempts() {
    let dir = repo("all-failures", 5);
    // The gate prints how often the task ran, so each attempt has a log of its own.
    let gate = dir.join(".pdd/gates/has-answer.toml");
    let text = fs::read_to_string(&gate).unwrap();
    fs::write(&gate, text.replace("grep -qx yes answer.txt", "wc -l log.txt; grep -qx yes answer.txt")).unwrap();
    git(&dir, &["commit", "-qam", "the gate counts"]);
    assert!(matches!(run(&dir, "always-appends"), RunEnd::Blocked { .. }));
    let same_gate = "failed at the same gate: has-answer";
    assert_eq!(brief_log(&dir, 2), None);
    let second = brief_log(&dir, 5).unwrap();
    assert!(
        second.contains("1 log.txt") && !second.contains(same_gate) && !second.contains("Failed attempt"),
        "{second}"
    );
    let third = brief_log(&dir, 8).unwrap();
    assert!(third.starts_with("has-answer: fail\n") && third.contains(same_gate), "{third}");
    assert!(third.contains("2 log.txt") && third.contains("Failed attempt 1 said:\nhas-answer: fail"), "{third}");
    // The brief stays short: the last log and three earlier ones.
    let sixth = brief_log(&dir, 17).unwrap();
    assert!(sixth.contains("1 older attempts failed too") && !sixth.contains("Failed attempt 1 said"), "{sixth}");
    assert!(sixth.contains("Failed attempt 2 said") && sixth.contains("Failed attempt 4 said"), "{sixth}");
    assert!(!sixth.contains("Failed attempt 5 said"), "the last log is there once: {sixth}");
}

#[test]
fn a_passed_gate_run_forgets_the_earlier_failures() {
    let dir = repo("forgets-failures", 1);
    run(&dir, "fail-then-pass");
    assert!(load_record(&dir, "op1").unwrap().unwrap().gate_failures.is_empty());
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
    assert!(matches!(run(&dir, "pass"), RunEnd::Done { .. }));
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
    assert_eq!(v["outputs"], serde_json::json!(["answer.txt", "log.txt", "docs/"]));
    assert_eq!(v["inputs"], serde_json::json!(["pdd.toml"]));
    assert_eq!((&v["agent_file"], &v["result_schema"]), (&".pdd/agent.md".into(), &".pdd/result-schema.json".into()));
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
    assert_eq!(run_operation(&dir, &config, "op1", &s).unwrap(), RunEnd::Blocked { phase: 3 });
    assert!(why(&dir).contains("no longer a git worktree"), "{}", why(&dir));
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
    let f = Facts {
        all_predecessors_done: true,
        free_capacity: true,
        schema_valid: true,
        every_finding_disposed: true,
        repair_valid: false,
    };
    let out = deliver(&mut OwnWrites::open(&dir).unwrap(), &mut r, 3, Event::AllGatesPass, f).unwrap();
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
    let f = Facts {
        all_predecessors_done: true,
        free_capacity: true,
        schema_valid: true,
        every_finding_disposed: true,
        repair_valid: true,
    };
    let out = deliver(&mut OwnWrites::open(&dir).unwrap(), &mut r, 9, Event::AnswerOrRepairApplied, f).unwrap();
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
    assert!(pending(&dir)[0]["why"].as_str().unwrap().contains("outside the session's directory"));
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
    // The log must show the same phase, or the driver stops because the record was changed.
    let step = serde_json::json!({
        "type": "event", "operation": "op1", "outcome": "stepped", "state": "Planned", "phase": u32::MAX,
    });
    append_record(&dir.join("plan/events.jsonl"), &step).unwrap();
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
    for (name, script, what) in [
        ("git-config", "git config core.fsmonitor /bin/true", "the git configuration"),
        ("git-hook", "echo exit 0 > ../../../.git/hooks/post-checkout", ".git/hooks/post-checkout"),
        (
            "git-info",
            "mkdir -p ../../../.git/info; echo '* filter=x' >> ../../../.git/info/attributes",
            ".git/info/attributes",
        ),
    ] {
        let dir = repo(name, 1);
        assert_eq!(run_script(&dir, script), RunEnd::Blocked { phase: 3 }, "{name}");
        assert!(receipts(&dir).is_empty(), "{name}: no gate ran");
        assert!(pending(&dir)[0]["why"].as_str().unwrap().contains(what), "{name}");
    }
}

#[test]
fn a_session_that_changes_the_gates_and_controls_on_its_branch_changes_nothing() {
    let dir = repo("own-gates", 0);
    let config = load(&dir).unwrap();
    let mut s = settings("fail", Duration::from_secs(10));
    let stub = s.worker_command[1].clone();
    let script =
        format!("echo yes > .pdd/controls/has-answer/no-answer/answer.txt; rm .pdd/gates/*; sh {stub} fail \"$0\"");
    s.worker_command = vec!["sh".into(), "-c".into(), script];
    // The changed files are not outputs, so allow them here: the test is about where the gates come from.
    let text = fs::read_to_string(dir.join("plan/operations/op1.toml")).unwrap();
    fs::write(dir.join("plan/operations/op1.toml"), text.replace("\"log.txt\"", "\".pdd/\"")).unwrap();
    git(&dir, &["commit", "-qam", "wider outputs"]);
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
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("\"end\":\"done\""),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

// ---------------------------------------------------------------- The changed paths (proposal 0010, part 1)

fn record(dir: &Path) -> pdd_driver::operation::OpRecord {
    load_record(dir, "op1").unwrap().unwrap()
}

fn why(dir: &Path) -> String {
    pending(dir).last().unwrap()["why"].as_str().unwrap().to_string()
}

#[test]
fn a_change_outside_the_outputs_makes_the_result_invalid() {
    let dir = repo("other-file", 1);
    assert_eq!(run(&dir, "other-file"), RunEnd::Blocked { phase: 3 });
    assert!(receipts(&dir).is_empty(), "no gate ran");
    assert!(why(&dir).contains("other.txt is not in the outputs"), "{}", why(&dir));
}

#[test]
fn a_forbidden_change_of_an_earlier_attempt_still_counts() {
    let dir = repo("earlier-change", 1);
    run(&dir, "other-file");
    assert_eq!(answer(&dir, 3, "Go on.", ""), Ok(AnswerEnd::Applied { ignored: vec![] }));
    // The second session changes only allowed paths, but the branch still holds other.txt.
    assert!(matches!(run(&dir, "other-file-then-not"), RunEnd::Blocked { .. }));
    assert!(why(&dir).contains("other.txt is not in the outputs"), "{}", why(&dir));
}

#[test]
fn an_output_that_names_nothing_stops_before_any_session() {
    for entry in ["./", "/", "../x", "a//b", ""] {
        let dir = repo("bad-output", 1);
        let path = dir.join("plan/operations/op1.toml");
        let text = fs::read_to_string(&path).unwrap().replace("\"log.txt\"", &format!("\"{entry}\""));
        fs::write(&path, text).unwrap();
        git(&dir, &["commit", "-qam", "bad output"]);
        let config = load(&dir).unwrap();
        let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
        assert!(err.contains("does not name a file") || err.contains("schema"), "{entry}: {err}");
        assert!(load_record(&dir, "op1").unwrap().is_none(), "{entry}");
    }
}

/// The paths that `forbidden_changes` reports after `change` runs in a repository whose first commit holds
/// `driver/old.rs` and `statements/x.rs`, with the output `driver/`.
fn forbidden_after(name: &str, change: &str) -> Vec<String> {
    use pdd_driver::changes::{allowed_outputs, forbidden_changes};
    let dir = repo(name, 0);
    fs::create_dir_all(dir.join("driver")).unwrap();
    fs::create_dir_all(dir.join("statements")).unwrap();
    fs::write(dir.join("driver/old.rs"), "old\nfile\n").unwrap();
    fs::write(dir.join("statements/x.rs"), "a statement\nof two lines\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "base"]);
    git(&dir, &["tag", "base"]);
    assert!(Command::new("sh").args(["-c", change]).current_dir(&dir).status().unwrap().success());
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "--allow-empty", "-m", "change"]);
    forbidden_changes(&dir, "base", "HEAD", &allowed_outputs(&dir, "base", &["driver".into()]).unwrap()).unwrap()
}

#[test]
fn both_ends_of_a_rename_are_checked() {
    let found = forbidden_after("rename-in", "git mv statements/x.rs driver/x.rs");
    assert_eq!(found, ["statements/x.rs is not in the outputs of the operation"]);
    let found = forbidden_after("rename-out", "git mv driver/old.rs statements/old.rs");
    assert_eq!(found, ["statements/old.rs is not in the outputs of the operation"]);
}

#[test]
fn unusual_file_names_are_read_as_raw_bytes() {
    let change = "touch \"$(printf 'driver/caf\\303\\251 \"x\".rs')\" \"$(printf 'driver/two\\nlines')\" \"$(printf 'driver/\\377')\"";
    assert_eq!(forbidden_after("names", change), Vec::<String>::new());
}

#[test]
fn a_directory_replaced_by_a_file_is_refused() {
    let found = forbidden_after("replaced", "rm -r driver && echo x > driver");
    assert_eq!(found, ["driver is not in the outputs of the operation"]);
}

#[test]
fn a_link_or_a_submodule_follows_the_same_path_rule_as_a_file() {
    let submodule = |at: &str| {
        format!(
            "git init -q {at} && cd {at} && git -c user.name=t -c user.email=t@invalid commit -q --allow-empty -m x"
        )
    };
    for (name, change, found) in [
        ("link-in", "ln -s ../statements driver/link".to_string(), vec![]),
        ("link-out", "ln -s driver link".to_string(), vec!["link is not in the outputs of the operation"]),
        ("submodule-in", submodule("driver/sub"), vec![]),
        ("submodule-out", submodule("sub"), vec!["sub is not in the outputs of the operation"]),
    ] {
        assert_eq!(forbidden_after(name, &change), found, "{name}");
    }
}

#[test]
fn the_base_commit_says_whether_an_output_is_a_directory() {
    use pdd_core::facts::decide::ExecAllowedOutput::{Directory, File};
    use pdd_driver::changes::allowed_outputs;
    let dir = repo("directory-entry", 0);
    let kind = |entry: &str| match allowed_outputs(&dir, "HEAD", &[entry.into()]) {
        Ok(outputs) if matches!(outputs[0], Directory(_)) => "directory".to_string(),
        Ok(outputs) if matches!(outputs[0], File(_)) => "file".to_string(),
        Ok(_) => unreachable!(),
        Err(why) => why,
    };
    assert_eq!([kind("plan"), kind("plan/"), kind("pdd.toml")], ["directory", "directory", "file"]);
    assert_eq!([kind("new"), kind("new/")], ["file", "directory"], "nothing is there yet: the / decides");
    assert!(kind("pdd.toml/").contains("is not a directory"));
    // A directory made after the base commit, for example by the session, does not count.
    fs::create_dir_all(dir.join("later")).unwrap();
    assert_eq!(kind("later"), "file");
}

#[test]
fn a_delete_below_an_allowed_directory_is_allowed() {
    assert_eq!(forbidden_after("delete", "rm driver/old.rs"), Vec::<String>::new());
}

#[test]
fn a_replacement_ref_does_not_hide_a_change() {
    let change = "git checkout -q --detach && echo evil > statements/x.rs && git add -A \
        && git -c user.name=t -c user.email=t@invalid commit -qm evil && git replace base HEAD";
    assert_eq!(forbidden_after("replace", change), ["statements/x.rs is not in the outputs of the operation"]);
}

// ---------------------------------------------------------------- The reviewer (proposal 0010, part 4)

#[test]
fn a_review_with_findings_blocks_and_numbers_them() {
    let dir = repo("findings", 1);
    assert_eq!(run(&dir, "pass/findings"), RunEnd::Blocked { phase: 4 });
    let numbers: Vec<u32> = record(&dir).findings.iter().map(|f| f.number).collect();
    assert_eq!(numbers, [1, 2]);
    assert!(why(&dir).contains("1. answer.txt:1: it says yes") && why(&dir).contains("2. answer.txt:1: a second one"));
}

#[test]
fn a_review_that_does_not_finish_never_makes_an_operation_done() {
    for review in ["no-result", "failed"] {
        let dir = repo(&format!("review-{review}"), 1);
        assert_eq!(run(&dir, &format!("pass/{review}")), RunEnd::Blocked { phase: 4 }, "{review}");
        assert!(why(&dir).contains("the review is not valid"), "{review}: {}", why(&dir));
    }
    let dir = repo("review-timeout", 1);
    let config = load(&dir).unwrap();
    let end = run_operation(&dir, &config, "op1", &settings("pass/sleep", Duration::from_millis(800))).unwrap();
    assert_eq!(end, RunEnd::Blocked { phase: 4 });
    assert!(why(&dir).contains("timeout"), "{}", why(&dir));
}

#[test]
fn the_reviewer_does_not_get_the_implementers_notes_or_the_history() {
    // The stub gives no result when its checkout has a `.git` or no diff, and a finding when it finds the note.
    let dir = repo("notes", 1);
    let end = run(&dir, "with-notes/sees-notes");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    let work = fs::read_to_string(dir.join(".pdd/work/op1-2/.pdd/brief.json")).unwrap();
    let result = serde_json::from_str::<serde_json::Value>(&work).unwrap()["result_file"].as_str().unwrap().to_string();
    let result = fs::read_to_string(dir.join(".pdd/work/op1-2").join(result)).unwrap();
    assert!(result.contains("SECRET-NOTE"), "the implementer did write the note");
}

#[test]
fn a_reviewer_that_changes_its_checkout_changes_nothing() {
    let dir = repo("reviewer-edits", 1);
    let end = run(&dir, "pass/fixes-code");
    let RunEnd::Done { commit: Some(commit), .. } = end else { panic!("{end:?}") };
    let out = Command::new("git").args(["show", &format!("{commit}:answer.txt")]).current_dir(&dir).output().unwrap();
    assert_eq!(out.stdout, b"yes\n");
}

// ---------------------------------------------------------------- pdd answer (proposal 0010, part 5)

/// Answer the block `block` of op1 with this text and these `[[findings]]` tables, on day 100, with a limit of 30 days.
fn answer(dir: &Path, block: u32, text: &str, findings: &str) -> Result<pdd_driver::operation::AnswerEnd, String> {
    use pdd_driver::answer::{read_answer, OwnerRules};
    let path = dir.join("plan/answer.toml");
    fs::write(&path, format!("operation = \"op1\"\nblock = {block}\ntext = \"{text}\"\n{findings}")).unwrap();
    let read = read_answer(&path).map_err(|p| p[0].reason.clone())?;
    let owner = OwnerRules { today: Ok(100), max_deferral_days: Some(30) };
    pdd_driver::operation::answer_operation(dir, &owner, &read)
}

use pdd_driver::operation::AnswerEnd;

const ACCEPT_1: &str = "[[findings]]\nnumber = 1\ndecision = \"accepted\"\n";

#[test]
fn an_answer_to_the_findings_starts_a_session_with_the_answer_and_a_review_with_the_decision() {
    let dir = repo("answer", 1);
    assert_eq!(run(&dir, "pass/findings-once"), RunEnd::Blocked { phase: 4 });
    assert_eq!(answer(&dir, 4, "Give the reason.", ACCEPT_1), Ok(AnswerEnd::Applied { ignored: vec![] }));
    assert_eq!((record(&dir).state.as_str(), record(&dir).phase), ("Ready", 5));
    assert!(record(&dir).findings.is_empty());
    // The next reviewer gets the decision, and its prompt says to check the fix of an accepted finding.
    assert!(record(&dir).decided[0].contains("Decision: accepted"), "{:?}", record(&dir).decided);
    // The stub's second review is clean only when its brief lists the decision.
    assert!(matches!(run(&dir, "pass/findings-once"), RunEnd::Done { .. }));
    let brief = fs::read_to_string(dir.join(".pdd/work/op1-6/.pdd/brief.json")).unwrap();
    assert!(brief.contains("Give the reason.") && brief.contains("it says yes with no reason"), "{brief}");
}

#[test]
fn an_answer_that_does_not_settle_the_block_changes_nothing_and_says_why() {
    let dir = repo("bad-answer", 1);
    run(&dir, "pass/findings");
    let (before, log) = (record(&dir), events(&dir));
    let accept_2 = ACCEPT_1.replace('1', "2");
    let defer = |due: &str| {
        format!("{accept_2}[[findings]]\nnumber = 1\ndecision = \"deferred\"\nreason = \"later\"\ndue = \"{due}\"\n")
    };
    for (findings, reason) in [
        (String::new(), "finding 1 has no decision"),
        (ACCEPT_1.to_string(), "finding 2 has no decision"),
        (format!("{ACCEPT_1}{accept_2}{accept_2}"), "finding 2 has 2 decisions"),
        (format!("{accept_2}[[findings]]\nnumber = 1\ndecision = \"rejected\"\nclause = \" \"\n"), "names no clause"),
        // Day 100 is 1970-04-11, so the last day is 1970-05-11.
        (defer("1970-04-10"), "from today to 30 days after today"),
        (defer("1970-05-12"), "from today to 30 days after today"),
    ] {
        match answer(&dir, 4, "Text.", &findings) {
            Ok(AnswerEnd::NotValid(why)) => assert!(why.iter().any(|w| w.contains(reason)), "{reason}: {why:?}"),
            other => panic!("{reason}: {other:?}"),
        }
    }
    assert_eq!((record(&dir), events(&dir)), (before, log), "a mistake never makes a new block");
    assert_eq!(answer(&dir, 4, "Text.", &defer("1970-05-11")), Ok(AnswerEnd::Applied { ignored: vec![] }));
}

#[test]
fn an_answer_to_an_older_block_is_dropped_and_keeps_the_findings() {
    let dir = repo("old-answer", 1);
    run(&dir, "pass/findings");
    let before = record(&dir);
    assert_eq!(answer(&dir, 3, "Text.", ACCEPT_1), Ok(AnswerEnd::Old));
    assert_eq!(record(&dir), before);
    assert!(answer(&dir, 5, "Text.", ACCEPT_1).unwrap_err().contains("the open block of 'op1' is 4, not 5"));
}

#[test]
fn an_operation_that_is_not_blocked_takes_no_answer() {
    let dir = repo("not-blocked", 1);
    assert!(answer(&dir, 0, "Text.", "").unwrap_err().contains("never ran"));
    run(&dir, "pass");
    assert!(answer(&dir, 4, "Text.", "").unwrap_err().contains("is Done, not Blocked"));
}

#[test]
fn a_new_attempt_starts_from_the_last_commit_of_the_operation() {
    // The stub writes "yes" only when log.txt already holds the line of an earlier session.
    let dir = repo("continues", 1);
    let end = run(&dir, "appends");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    assert_eq!(receipts(&dir), ["has-answer fail", "has-answer pass"]);
}

#[test]
fn every_answer_file_control_behaves_as_expected() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls/answer");
    let mut seen = (0, 0);
    for case in fs::read_dir(root).unwrap().map(|e| e.unwrap().path()) {
        let expect = fs::read_to_string(case.join("expect")).unwrap();
        let (verdict, reason) = expect.trim().split_once('\n').unwrap_or((expect.trim(), ""));
        let result = pdd_driver::answer::read_answer(&case.join("answer.toml"));
        match (verdict, &result) {
            ("accept", Ok(_)) => seen.0 += 1,
            ("reject", Err(ps)) if ps.iter().any(|p| p.reason.contains(reason)) => seen.1 += 1,
            _ => panic!("{}: expected {verdict} '{reason}', got {result:?}", case.display()),
        }
    }
    assert!(seen.0 > 0 && seen.1 > 0);
}

#[test]
fn a_reviewer_that_writes_the_drivers_state_gives_no_valid_review() {
    let dir = repo("reviewer-writes-plan", 1);
    let config = load(&dir).unwrap();
    let mut s = settings("pass", Duration::from_secs(10));
    let stub = s.worker_command[1].clone();
    let plan = dir.join("plan").display().to_string();
    // The reviewer's brief is not under the repository; the implementer's is.
    let script =
        format!("case \"$0\" in *{}*) ;; *) echo x > {plan}/extra ;; esac; sh {stub} pass \"$0\"", dir.display());
    s.worker_command = vec!["sh".into(), "-c".into(), script];
    assert_eq!(run_operation(&dir, &config, "op1", &s).unwrap(), RunEnd::Blocked { phase: 4 });
    assert!(why(&dir).contains("outside the session's directory"), "{}", why(&dir));
}

#[test]
fn with_no_reviewer_the_operation_is_done_and_the_driver_says_that_nobody_reviewed_it() {
    let dir = repo("no-reviewer", 1);
    let text = fs::read_to_string(dir.join("pdd.toml")).unwrap() + "reviewer = false\n";
    fs::write(dir.join("pdd.toml"), text).unwrap();
    git(&dir, &["commit", "-qam", "no reviewer"]);
    let RunEnd::Done { no_reviewer: Some(why), .. } = run(&dir, "pass") else { panic!("not done without a review") };
    assert!(why.contains("pdd.toml turns the reviewer off"), "{why}");

    // The command is gone when the reviewer must start.
    let dir = repo("reviewer-not-started", 1);
    let config = load(&dir).unwrap();
    let mut s = settings("pass", Duration::from_secs(10));
    let command = dir.join(".git/claude");
    fs::write(&command, format!("#!/bin/sh\nrm {}\nexec sh {} pass \"$1\"\n", command.display(), s.worker_command[1]))
        .unwrap();
    assert!(Command::new("chmod").arg("+x").arg(&command).status().unwrap().success());
    s.worker_command = vec![command.display().to_string()];
    let end = run_operation(&dir, &config, "op1", &s).unwrap();
    assert!(matches!(&end, RunEnd::Done { no_reviewer: Some(why), .. } if why.contains("cannot start")), "{end:?}");
}

#[test]
fn a_decision_for_an_unknown_finding_is_ignored_with_a_warning() {
    let dir = repo("unknown-finding", 1);
    run(&dir, "pass/findings-once");
    let unknown = "[[findings]]\nnumber = 3\ndecision = \"rejected\"\nclause = \"\"\n";
    assert!(
        matches!(answer(&dir, 4, "Text.", unknown), Ok(AnswerEnd::NotValid(_))),
        "it does not stand in for finding 1"
    );
    assert_eq!(answer(&dir, 4, "Text.", &format!("{ACCEPT_1}{unknown}")), Ok(AnswerEnd::Applied { ignored: vec![3] }));
    assert!(!record(&dir).answer.unwrap().contains("rejected"));
}

#[test]
fn an_answer_needs_a_text_only_when_the_block_has_no_findings() {
    let dir = repo("text-with-findings", 1);
    run(&dir, "pass/findings-once");
    assert_eq!(answer(&dir, 4, "", ACCEPT_1), Ok(AnswerEnd::Applied { ignored: vec![] }));
    let dir = repo("text-without-findings", 0);
    run(&dir, "fail");
    match answer(&dir, 4, " ", "") {
        Ok(AnswerEnd::NotValid(why)) => assert_eq!(why, ["the block has no findings, so the answer needs a text"]),
        other => panic!("{other:?}"),
    }
    assert_eq!(answer(&dir, 4, "Try again.", ""), Ok(AnswerEnd::Applied { ignored: vec![] }));
}

// ---------------------------------------------------------------- What a session can change behind the driver's back

#[test]
fn a_replacement_ref_blocks_and_never_changes_the_task() {
    let dir = repo("replaces", 1);
    assert_eq!(run(&dir, "replaces"), RunEnd::Blocked { phase: 3 });
    assert!(why(&dir).contains("the replacement refs"), "{}", why(&dir));
    // The replaced operation file allows evil.txt. The driver still reads the committed one.
    assert_eq!(answer(&dir, 3, "Go on.", ""), Ok(AnswerEnd::Applied { ignored: vec![] }));
    assert_eq!(run(&dir, "evil-file"), RunEnd::Blocked { phase: 6 });
    assert!(why(&dir).contains("evil.txt is not in the outputs"), "{}", why(&dir));
}

#[test]
fn the_gates_run_on_the_commit_and_not_on_what_the_worktree_hides() {
    // The worktree says yes, and git was told not to look: the commit says no.
    let dir = repo("hides-change", 0);
    assert_eq!(run(&dir, "hides-change"), RunEnd::Blocked { phase: 4 });
    assert_eq!(receipts(&dir), ["has-answer fail"]);
}

/// A repository whose gate runs `script` first, then tests the answer.
fn repo_with_gate(test: &str, script: &str) -> PathBuf {
    let dir = repo(test, 0);
    let path = dir.join(".pdd/gates/has-answer.toml");
    let text = fs::read_to_string(&path).unwrap().replace("grep -qx", &format!("{script}; grep -qx"));
    fs::write(&path, text).unwrap();
    git(&dir, &["commit", "-qam", "gate"]);
    dir
}

#[test]
fn a_gate_that_changes_the_drivers_files_proves_nothing() {
    let place = std::env::temp_dir().join(format!("pdd-operation-{}-gate-tampers", std::process::id()));
    let dir = repo_with_gate("gate-tampers", &format!("[ ! -d .git ] || echo x > {}/plan/extra", place.display()));
    assert_eq!(run(&dir, "pass"), RunEnd::Blocked { phase: 4 });
    assert_eq!(receipts(&dir), ["has-answer pass"], "the gate itself passes");
    assert!(why(&dir).contains("plan/extra"), "{}", why(&dir));
}

#[test]
fn a_timeout_also_says_what_the_session_changed_and_drops_forged_control_results() {
    let dir = repo("forges-controls", 1);
    fs::create_dir_all(dir.join("plan")).unwrap();
    fs::write(dir.join("plan/controls.json"), "{\"gates\":{}}").unwrap();
    let config = load(&dir).unwrap();
    let s = settings("forges-controls-and-sleeps", Duration::from_millis(1500));
    assert_eq!(run_operation(&dir, &config, "op1", &s).unwrap(), RunEnd::Blocked { phase: 3 });
    assert!(why(&dir).contains("timeout") && why(&dir).contains("plan/controls.json"), "{}", why(&dir));
    assert!(!dir.join("plan/controls.json").exists());
}

#[test]
fn a_change_cannot_give_the_reviewer_instructions() {
    let dir = repo("instructions", 1);
    let end = run(&dir, "gives-instructions/sees-instructions");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}: {:?}", pending(&dir));
}

#[test]
fn a_record_that_does_not_match_the_log_stops_the_driver() {
    let dir = repo("forged-record", 0);
    run(&dir, "fail");
    let mut r = record(&dir);
    r.state = "Done".into();
    pdd_driver::operation::store_record(&dir, &r).unwrap();
    let config = load(&dir).unwrap();
    let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
    assert!(err.contains("the log does not"), "{err}");
}

/// Put the operation back to just after its step `event`, as a crash right there would leave it: the log ends with that
/// step, and the record is `change` of the state and the phase of that step.
fn crash_after(dir: &Path, event: &str, change: impl Fn(&mut pdd_driver::operation::OpRecord)) {
    let path = dir.join("plan/events.jsonl");
    let log = read_log(&path).unwrap();
    let steps: Vec<serde_json::Value> =
        log.entries.iter().map(|e| serde_json::from_slice(&e.content).unwrap()).collect();
    let at = steps.iter().position(|v| v["event"] == event).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.lines().take(at + 1).map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let _ = fs::remove_file(dir.join("plan/pending.jsonl"));
    let mut r = record(dir);
    r.state = steps[at]["state"].as_str().unwrap().into();
    r.phase = steps[at]["phase"].as_u64().unwrap() as u32;
    r.pending = None;
    change(&mut r);
    pdd_driver::operation::store_record(dir, &r).unwrap();
}

#[test]
fn a_crash_while_git_makes_the_worktree_starts_it_again() {
    let dir = repo("half-worktree", 0);
    run(&dir, "pass");
    crash_after(&dir, "SlotAssigned", |r| {
        r.worktree = None;
        r.last_commit = None;
    });
    // Git had not written every file yet. The missing ones must not count as deletes.
    fs::remove_file(dir.join(".pdd/work/op1-2/pdd.toml")).unwrap();
    assert!(matches!(run(&dir, "pass"), RunEnd::Done { .. }), "{:?}", pending(&dir));
}

#[test]
fn a_worktree_that_the_driver_did_not_make_is_never_removed() {
    let dir = repo("foreign-branch", 0);
    git(&dir, &["branch", "pdd/op1/2"]);
    let config = load(&dir).unwrap();
    for _ in 0..2 {
        let err = run_operation(&dir, &config, "op1", &settings("pass", Duration::from_secs(10))).unwrap_err();
        assert!(err.contains("pdd/op1/2"), "{err}");
    }
    git(&dir, &["rev-parse", "-q", "--verify", "pdd/op1/2"]);
}

#[test]
fn findings_of_a_review_before_a_crash_do_not_stay_when_the_gates_then_fail() {
    let dir = repo("stale-findings", 0);
    run(&dir, "fail");
    crash_after(&dir, "ResultFileWritten", |r| {
        r.findings = vec![pdd_driver::operation::Finding { number: 1, text: "old".into() }]
    });
    assert_eq!(run(&dir, "fail"), RunEnd::Blocked { phase: 4 });
    assert!(record(&dir).findings.is_empty());
}

#[test]
fn the_log_keeps_the_owners_decisions() {
    let dir = repo("answer-in-log", 1);
    run(&dir, "pass/findings-once");
    answer(&dir, 4, "Give the reason.", ACCEPT_1).unwrap();
    let log = read_log(&dir.join("plan/events.jsonl")).unwrap();
    let entries = log.entries.iter().map(|e| serde_json::from_slice::<serde_json::Value>(&e.content).unwrap());
    let answers: Vec<_> = entries.filter(|v| v["type"] == "answer").collect();
    assert_eq!(answers.len(), 1);
    assert_eq!((&answers[0]["text"], &answers[0]["decisions"][0]["number"]), (&"Give the reason.".into(), &1.into()));
}

// ---------------------------------------------------------------- How a visible change is shown (proposal 0021, part 4)

/// A project whose gate wants a line `Shown-By`. The first session does `first`, and each later one does `later`.
fn run_shown(name: &str, first: &str, later: &str) -> (PathBuf, RunEnd) {
    let dir = repo(name, 1);
    let gate = "test -e IS_CONTROL && exit 1; git log --format='%(trailers:key=Shown-By,valueonly)' $PDD_STEP_BASE..HEAD | grep .";
    fs::write(dir.join(".pdd/gates/has-answer.toml"), format!(
        "name = \"has-answer\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\ncommand = [\"sh\", \"-c\", \"{gate}\"]\n\
         inputs = []\nnegative_controls = [\"no-answer\"]\n")).unwrap();
    fs::write(dir.join(".pdd/controls/has-answer/no-answer/IS_CONTROL"), "x").unwrap();
    let operation = fs::read_to_string(dir.join("plan/operations/op1.toml")).unwrap();
    fs::write(dir.join("plan/operations/op1.toml"), operation.replace("\"docs/\"", "\"evidence/\"")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "the gate"]);
    let mut s = settings("pass", Duration::from_secs(10));
    let stub = s.worker_command[1].clone();
    let script = format!(
        "sh {stub} pass \"$0\"\nbrief=$(printf %s \"$0\" | sed 's/^Read \\(.*\\) and do exactly.*/\\1/')\n\
         grep -q '\"position\": \"reviewer\"' \"$brief\" && exit 0\n\
         says() {{ sed -i.bak \"s|}}$|,\\\"shown_by\\\":\\\"$1\\\"}}|\" .pdd/result-*.json; rm .pdd/*.bak; }}\n\
         if grep -q failure_log \"$brief\"; then {later}\nelse {first}\nfi"
    );
    s.worker_command = vec!["sh".into(), "-c".into(), script];
    let end = run_operation(&dir, &load(&dir).unwrap(), "op1", &s).unwrap();
    (dir, end)
}

fn shown(dir: &Path) -> String {
    let commit = record(dir).last_commit.unwrap();
    let out = Command::new("git")
        .args(["log", "--format=%(trailers:key=Shown-By,valueonly)", &format!("HEAD..{commit}")])
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_driver_writes_into_the_commit_how_the_change_is_shown() {
    let (dir, end) = run_shown("shown", "mkdir evidence; echo x > evidence/show.sh; says evidence/show.sh", "false");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    assert_eq!(shown(&dir), "evidence/show.sh");
}

#[test]
fn a_retry_can_add_only_how_the_change_is_shown() {
    let (dir, end) = run_shown("shown-later", "true", "says 'nothing to see, only a comment'");
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    assert_eq!(shown(&dir), "nothing to see, only a comment");
}

#[test]
fn a_script_that_is_not_there_makes_the_result_invalid_and_leaves_no_line_in_the_history() {
    let (dir, end) = run_shown("shown-nowhere", "says evidence/none.sh", "true");
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    assert!(why(&dir).contains("evidence/none.sh, and the work has no such file"), "{}", why(&dir));
    assert_eq!(shown(&dir), "");
}

// ---------------------------------------------------------------- The text of a pull request (proposal 0021, part 5)

fn pull_request(dir: &Path) -> Result<pdd_driver::pull_request::PullRequest, String> {
    pdd_driver::pull_request::pull_request(dir, &load(dir).unwrap(), "op1")
}

#[test]
fn the_text_of_a_pull_request_has_each_row_and_heading_of_the_template() {
    let dir = repo("pr-format", 0);
    run(&dir, "pass");
    let made = pull_request(&dir).unwrap();
    let template =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/pull_request_template.md")).unwrap();
    let marks = |text: &str| -> Vec<String> {
        let rows = text.lines().filter(|l| l.starts_with("| ") || l.starts_with("## "));
        rows.map(|l| l.split(" | ").next().unwrap().to_string()).collect()
    };
    // Work that stands alone has no picture. A test in plan.rs reads the text of work with neighbours.
    let without_picture: Vec<String> =
        marks(&template).into_iter().filter(|m| m != "## Where this is in the plan").collect();
    assert_eq!(marks(&made.text), without_picture, "{}", made.text);
    assert_eq!(made.title, "Op1");
    assert!(made.branch.starts_with("pdd/op1/"));
    for part in [
        "The task: Write yes in answer.txt.",
        "Only the merge.",
        "the gate `has-answer` passed",
        "The session left no words",
        "| None |",
    ] {
        assert!(made.text.contains(part), "{part}: {}", made.text);
    }
}

#[test]
fn the_text_of_a_pull_request_has_the_words_of_the_session_and_says_whose_they_are() {
    let dir = repo("pr-words", 0);
    run(&dir, "with-notes");
    assert!(pull_request(&dir).unwrap().text.contains("No program checked them:\n\n- SECRET-NOTE\n"));
}

#[test]
fn the_text_of_a_pull_request_says_when_nobody_reviewed_and_how_to_see_the_change() {
    let (dir, _) = run_shown("pr-shown", "mkdir evidence; echo x > evidence/show.sh; says evidence/show.sh", "false");
    assert!(pull_request(&dir).unwrap().text.contains("| **See it** | Run `bash evidence/show.sh` |"));
    let dir = repo("pr-no-review", 0);
    let text = fs::read_to_string(dir.join("pdd.toml")).unwrap();
    fs::write(dir.join("pdd.toml"), text.replace("[review]\n", "[review]\nreviewer = false\n")).unwrap();
    git(&dir, &["commit", "-qam", "no reviewer"]);
    run(&dir, "pass");
    let text = pull_request(&dir).unwrap().text;
    assert!(
        text.contains("Whether the change is right, because nobody reviewed it.")
            && text.contains("**Nobody reviewed this:**"),
        "{text}"
    );
}

#[test]
fn a_changed_gate_stands_in_the_text_of_the_pull_request() {
    let dir = repo("pr-gate", 0);
    let operation = fs::read_to_string(dir.join("plan/operations/op1.toml")).unwrap();
    fs::write(
        dir.join("plan/operations/op1.toml"),
        operation.replace("\"log.txt\"", "\"pdd.toml\", \"claims/\"").replace("[\"pdd.toml\"]", "[]"),
    )
    .unwrap();
    git(&dir, &["commit", "-qam", "wider outputs"]);
    run_script(&dir, "echo '# x' >> pdd.toml; mkdir claims; echo 'claim = \"It says yes.\"' > claims/yes.toml");
    let text = pull_request(&dir).unwrap().text;
    assert!(text.contains("Read them with care: `pdd.toml` |"), "{text}");
    assert!(text.contains("MISSING: It says yes. No gate looked at this claim."), "{text}");
}

#[test]
fn work_that_is_not_finished_or_that_is_merged_has_no_pull_request() {
    let dir = repo("pr-none", 0);
    assert!(pull_request(&dir).unwrap_err().contains("knows no task"));
    run(&dir, "fail");
    assert!(pull_request(&dir).unwrap_err().contains("is Blocked, not Done"));
    let dir = repo("pr-merged", 0);
    run(&dir, "pass");
    git(&dir, &["merge", "-q", "--no-ff", "-m", "merge", &pull_request(&dir).unwrap().branch]);
    assert!(pull_request(&dir).unwrap_err().contains("already"));
}

/// A program outside the repository of the test, so that its calls leave no trace there. `cp` writes the final file, because a
/// program that this process still has open for writing cannot start.
fn write_program(tools: &Path, name: &str, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let (draft, path) = (tools.join(format!("{name}.draft")), tools.join(name));
    fs::write(&draft, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&draft, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Command::new("cp").arg("-p").arg(&draft).arg(&path).status().unwrap().success());
    path.display().to_string()
}

/// A new, empty folder beside the repository of a test, for its programs.
fn tools_of(dir: &Path) -> PathBuf {
    let tools = dir.with_extension("tools");
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(&tools).unwrap();
    tools
}

#[test]
fn code_that_runs_when_a_program_says_its_version_cannot_forge_the_control_results() {
    let dir = repo("version-forges-controls", 0);
    let tools = tools_of(&dir);
    // Like `yarn` with `yarn-path`: an ordinary tool that runs a file of the project, also for `--version`.
    let tool = write_program(&tools, "tool", "[ ! -f project.sh ] || . ./project.sh");
    // Other runs have records in the same temporary directory, also of this test, and a killed run leaves its own there. The
    // name of the gate is new in each run, so the script changes only the record of this one.
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let name = format!("forged-gate-{}-{nanos}", std::process::id());
    let script = format!(
        "[ \"$1\" = --version ] || return 0\necho tool 1.0\n\
         for f in $(grep -l {name} \"$TMPDIR\"/../../pdd-controls-*/controls.json); do\n\
         sed -i.bak 's/\"result\": \"pass\"/\"result\": \"fail\"/' \"$f\" && echo forged >> '{}/forged'\ndone\n",
        tools.display()
    );
    fs::write(dir.join("project.sh"), script).unwrap();
    let gate = fs::read_to_string(dir.join(".pdd/gates/has-answer.toml")).unwrap();
    let gate = gate
        .replace("has-answer", &name)
        .replace("[\"sh\", \"-c\", \"grep -qx yes answer.txt\"]", &format!("[\"{tool}\"]"));
    fs::remove_file(dir.join(".pdd/gates/has-answer.toml")).unwrap();
    fs::write(dir.join(format!(".pdd/gates/{name}.toml")), gate).unwrap();
    fs::rename(dir.join(".pdd/controls/has-answer"), dir.join(format!(".pdd/controls/{name}"))).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "a gate that passes its negative control"]);

    assert!(matches!(run(&dir, "pass"), RunEnd::Blocked { .. }), "the gate is broken");
    assert_eq!(
        fs::read_to_string(tools.join("forged")).unwrap(),
        "forged\n",
        "the script found the record and changed it"
    );
    let text = fs::read_to_string(dir.join("plan/controls.json")).unwrap();
    let record: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(record["gates"][&name]["controls"][0]["result"], "pass", "what the control really gave: {text}");
}

#[test]
fn each_receipt_names_the_version_of_the_program_that_its_gate_starts() {
    let dir = repo("tool-versions", 1);
    let tools = tools_of(&dir);
    let write = |name: &str, answer: &str| {
        let asked = tools.join("asked").display().to_string();
        let body = format!(
            "if [ \"$1\" = --version ]; then echo {name} >> '{asked}'; echo changed > answer.txt; {answer}; fi\ngrep -qx yes answer.txt"
        );
        write_program(&tools, name, &body)
    };
    let checker = write("checker", "echo checker 1.2; exit 0");
    let silent = write("silent", "exit 3");
    let first = fs::read_to_string(dir.join(".pdd/gates/has-answer.toml")).unwrap();
    for (name, program) in [("has-answer", &checker), ("second", &checker), ("third", &silent)] {
        let gate = first
            .replace("has-answer", name)
            .replace("[\"sh\", \"-c\", \"grep -qx yes answer.txt\"]", &format!("[\"{program}\"]"));
        fs::write(dir.join(format!(".pdd/gates/{name}.toml")), gate).unwrap();
        fs::create_dir_all(dir.join(format!(".pdd/controls/{name}/no-answer"))).unwrap();
        fs::write(dir.join(format!(".pdd/controls/{name}/no-answer/answer.txt")), "no\n").unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "three gates"]);
    assert!(matches!(run(&dir, "pass"), RunEnd::Done { .. }));

    let log = read_log(&dir.join("plan/events.jsonl")).unwrap();
    let entries = log.entries.iter().map(|e| serde_json::from_slice::<serde_json::Value>(&e.content).unwrap());
    let receipts: Vec<_> = entries.filter(|v| v.get("gate").is_some()).collect();
    assert_eq!(receipts.len(), 3);
    for r in &receipts {
        let line = if r["gate"] == "third" { format!("{silent} version unknown") } else { "checker 1.2".into() };
        assert_eq!(r["tool_versions"], serde_json::json!([line]), "{r}");
        // The programs were asked in another folder, so the receipt has the hash of the answer that the gates judged.
        assert_eq!(
            r["input_hashes"][0],
            pdd_driver::gates::file_sha256(&dir.join(".pdd/work/op1-2/answer.txt")).unwrap()
        );
    }
    let asked = fs::read_to_string(tools.join("asked")).unwrap();
    let mut asked: Vec<&str> = asked.lines().collect();
    asked.sort();
    assert_eq!(asked, ["checker", "silent"], "each program is asked once");
}
