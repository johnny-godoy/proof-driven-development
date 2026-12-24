//! A run of the whole plan with a stub in place of `claude` (proposal 0011): several sessions at once, what waits for
//! what, a session that changes the driver's files while another one runs, and a crash with two live sessions.
//!
//! The gate `no-no` fails when a text file of the candidate holds the line "no". The stub writes "yes" to `<id>.txt`.

use pdd_driver::config::load;
use pdd_driver::operation::{load_record, RunEnd, Settings};
use pdd_driver::receipts::{read_log, verify_log};
use pdd_driver::run::{run_operation, run_plan, PlanEnd};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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

/// A test repository, and a directory beside it for the notes of the stub.
struct Fixture {
    repo: PathBuf,
    notes: PathBuf,
}

/// One operation of a plan: its id, `after`, `inputs` and `outputs`.
type Op<'a> = (&'a str, &'a [&'a str], &'a [&'a str], &'a [&'a str]);

fn fixture(test: &str, sessions: u32, operations: &[Op]) -> Fixture {
    let root = std::env::temp_dir().join(format!("pdd-plan-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (repo, notes) = (root.join("repo"), root.join("notes"));
    fs::create_dir_all(&notes).unwrap();
    fs::create_dir_all(repo.join(".pdd/gates")).unwrap();
    fs::create_dir_all(repo.join(".pdd/controls/no-no/says-no")).unwrap();
    fs::create_dir_all(repo.join(".claude/agents")).unwrap();
    fs::create_dir_all(repo.join("plan/operations")).unwrap();
    let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plan/stub-claude.sh");
    fs::write(repo.join("pdd.toml"), format!(
        "[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = \"UTC\"\n[pool]\nsessions = {sessions}\n\
         [worker]\ncommand = [\"sh\", \"{}\", \"{}\", \"a=hang b=hang\"]\ntimeout_seconds = 60\n",
        stub.display(), notes.display(),
    )).unwrap();
    fs::write(
        repo.join(".pdd/gates/no-no.toml"),
        "name = \"no-no\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"if grep -qx no *.txt; then exit 1; fi\"]\ninputs = []\n\
         negative_controls = [\"says-no\"]\n",
    ).unwrap();
    fs::write(repo.join(".pdd/controls/no-no/says-no/x.txt"), "no\n").unwrap();
    fs::write(repo.join("start.txt"), "start\n").unwrap();
    fs::write(repo.join(".claude/agents/reviewer.md"), "You are the reviewer.\n").unwrap();
    fs::write(repo.join(".gitignore"), "plan/*\n!plan/operations/\n.pdd/work/\n").unwrap();
    operations.iter().for_each(|op| write_operation(&repo, op));
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "fixture"]);
    Fixture { repo, notes }
}

fn write_operation(repo: &Path, (id, after, inputs, outputs): &Op) {
    let text = format!(
        "id = \"{id}\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"Write yes.\"\n\
         inputs = {inputs:?}\noutputs = {outputs:?}\nafter = {after:?}\n"
    );
    fs::write(repo.join(format!("plan/operations/{id}.toml")), text).unwrap();
}

impl Fixture {
    fn settings(&self, modes: &str) -> Settings {
        let mut command = load(&self.repo).unwrap().project.worker.command;
        *command.last_mut().unwrap() = modes.into();
        let gate_timeout = Duration::from_secs(20);
        Settings { worker_command: command, worker_timeout: Duration::from_secs(20), gate_timeout, model: "stub".into() }
    }

    fn try_run(&self, modes: &str) -> Result<PlanEnd, String> {
        run_plan(&self.repo, &load(&self.repo).unwrap(), &self.settings(modes))
    }

    /// Run the plan and give each end in a few words, for example "a done".
    fn run(&self, modes: &str) -> Vec<String> {
        let end = self.try_run(modes).unwrap();
        assert!(verify_log(&self.repo.join("plan/events.jsonl")).unwrap());
        end.operations.iter().map(|(name, end)| format!("{name} {}", words(end))).collect()
    }

    fn sessions(&self) -> Vec<String> {
        let text = fs::read_to_string(self.notes.join("sessions")).unwrap_or_default();
        text.lines().map(String::from).collect()
    }

    /// The most sessions that ran at once.
    fn most_at_once(&self) -> i32 {
        let mut now = 0;
        self.sessions().iter().map(|l| { now += if l.starts_with('+') { 1 } else { -1 }; now }).max().unwrap_or(0)
    }

    fn state(&self, op: &str) -> Option<String> {
        load_record(&self.repo, op).unwrap().map(|r| r.state)
    }

    fn merge(&self, op: &str) {
        let commit = load_record(&self.repo, op).unwrap().unwrap().last_commit.unwrap();
        git(&self.repo, &["merge", "-q", "--no-ff", "-m", "merge", &commit]);
    }

    /// Change operation files and commit them.
    fn edit(&self, operations: &[Op]) {
        operations.iter().for_each(|op| write_operation(&self.repo, op));
        git(&self.repo, &["commit", "-qam", "edit"]);
    }

    fn answer(&self, op: &str) {
        let block = load_record(&self.repo, op).unwrap().unwrap().phase;
        let file = self.notes.join("answer.toml");
        fs::write(&file, format!("operation = \"{op}\"\nblock = {block}\ntext = \"Go on.\"\n")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("answer").args([&file, &self.repo]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }

    fn log_types(&self) -> Vec<String> {
        let log = read_log(&self.repo.join("plan/events.jsonl")).unwrap();
        let entry = |c: &[u8]| serde_json::from_slice::<serde_json::Value>(c).unwrap();
        log.entries.iter().filter_map(|e| entry(&e.content)["type"].as_str().map(String::from)).collect()
    }
}

fn words(end: &RunEnd) -> String {
    match end {
        RunEnd::Done { .. } => "done".into(),
        RunEnd::Merged { .. } => "merged".into(),
        RunEnd::Blocked { .. } => "blocked".into(),
        RunEnd::Waiting(w) => {
            let each: Vec<String> = w.iter().map(|w| format!("{}: {}", w.operation, w.why)).collect();
            format!("waits for {}", each.join(" | "))
        }
        other => format!("{other:?}"),
    }
}

#[test]
fn two_operations_with_different_files_run_at_the_same_time() {
    let f = fixture("two", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    // Each session ends well only when it sees the other one.
    assert_eq!(f.run("a=meet b=meet"), ["a done", "b done"]);
    assert!(f.most_at_once() >= 2);
}

#[test]
fn reviewer_and_worker_sessions_together_stay_under_the_limit() {
    for (limit, test) in [(1, "limit-1"), (2, "limit-2")] {
        let ops: [Op; 4] = [
            ("a", &[], &[], &["a.txt"]),
            ("b", &[], &[], &["b.txt"]),
            ("c", &[], &[], &["c.txt"]),
            ("d", &[], &[], &["d.txt"]),
        ];
        let f = fixture(test, limit, &ops);
        assert_eq!(f.run("a=slow b=slow c=slow d=slow"), ["a done", "b done", "c done", "d done"]);
        assert_eq!(f.sessions().len(), 16, "four workers and four reviewers");
        assert_eq!(f.most_at_once(), limit as i32);
    }
}

#[test]
fn with_one_session_the_waiting_reviewer_goes_before_the_next_worker() {
    let ops: [Op; 3] = [("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])];
    let f = fixture("reviewer-first", 1, &ops);
    // The worker of b takes the free place while the gates of a run. Its session is long, so the review of a then waits.
    f.run("b=long");
    let started: Vec<String> = f.sessions().into_iter().filter(|l| l.starts_with('+')).collect();
    assert_eq!(started[..3], ["+a implementer", "+b implementer", "+a reviewer"]);
}

#[test]
fn a_successor_starts_only_after_its_predecessor_is_merged_and_then_has_its_work() {
    // The names are against the order of the plan, so an order by name alone fails.
    let f = fixture("after", 2, &[("a", &["b"], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run(""), ["b done", "a waits for b: it is Done and waits for your merge"]);
    assert_eq!(f.state("a"), None);
    f.merge("b");
    assert_eq!(f.run(""), ["b merged", "a done"]);
    let work = load_record(&f.repo, "a").unwrap().unwrap().worktree.unwrap();
    assert!(Path::new(&work).join("b.txt").exists());
}

#[test]
fn files_stay_held_through_blocked_and_done_until_the_merge() {
    let f = fixture("held", 2, &[("a", &[], &[], &["dir/", "a.txt"]), ("b", &[], &[], &["b.txt", "dir/one.rs"])]);
    let waits = |how: &str| format!("b waits for a: it may change dir/, and this one may change dir/one.rs; it {how}");
    assert_eq!(f.run("a=block"), ["a blocked".to_string(), waits("is Blocked and waits for your answer")]);
    f.answer("a");
    assert_eq!(f.run(""), ["a done".to_string(), waits("is Done and waits for your merge")]);
    f.merge("a");
    assert_eq!(f.run(""), ["a merged", "b done"]);
}

#[test]
fn an_operation_waits_for_a_file_that_it_reads_or_that_the_other_one_reads() {
    let f = fixture("reads", 2, &[("a", &[], &["start.txt"], &["a.txt"]), ("b", &[], &["a.txt"], &["b.txt"])]);
    assert_eq!(f.run("")[1], "b waits for a: it may change a.txt, and this one reads a.txt; it is Done and waits for your merge");
    let f = fixture("is-read", 2, &[("a", &[], &["b.txt"], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run("")[1], "b waits for a: it reads b.txt, and this one may change b.txt; it is Done and waits for your merge");
    let f = fixture("both-read", 2, &[("a", &[], &["start.txt"], &["a.txt"]), ("b", &[], &["start.txt"], &["b.txt"])]);
    assert_eq!(f.run("a=meet b=meet"), ["a done", "b done"]);
}

#[test]
fn a_plan_with_an_unknown_predecessor_or_a_circle_starts_nothing() {
    let f = fixture("unknown", 2, &[("a", &["x"], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let why = f.try_run("").unwrap_err();
    assert!(why.contains("'a' waits for 'x', which is not in the plan"), "{why}");
    let f = fixture("circle", 2, &[("a", &["b"], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])]);
    let why = f.try_run("").unwrap_err();
    assert!(why.contains("'a' is in or behind a circle") && why.contains("'b' is in") && !why.contains("'c'"), "{why}");
    assert!(f.sessions().is_empty());
}

#[test]
fn an_operation_that_blocks_does_not_stop_the_others() {
    let f = fixture("one-blocks", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run("a=block"), ["a blocked", "b done"]);
}

#[test]
fn a_run_of_one_operation_refuses_one_that_has_to_wait_and_runs_no_other() {
    let f = fixture("one", 2, &[("a", &[], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"])]);
    let config = load(&f.repo).unwrap();
    let end = run_operation(&f.repo, &config, "b", &f.settings("")).unwrap();
    assert_eq!(words(&end), "waits for a: it has not started");
    assert!(f.sessions().is_empty());
    assert!(matches!(run_operation(&f.repo, &config, "a", &f.settings("")).unwrap(), RunEnd::Done { .. }));
    assert_eq!(f.state("b"), None);
}

#[test]
fn when_a_session_changes_the_drivers_files_no_session_of_that_time_counts() {
    let ops: [Op; 3] = [("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])];
    let f = fixture("tamper", 2, &ops);
    let ends = f.run("a=tamper b=hang");
    assert_eq!(ends[..2], ["a blocked", "b blocked"]);
    assert!(ends[2].contains("starts nothing new") && ends[2].contains("plan/extra"), "{ends:?}");
    assert!(!f.sessions().iter().any(|l| l.contains("+c")), "c started nothing");
    // The next run starts with the owner's eyes on the blocks, and the untouched operation goes on.
    assert_eq!(f.run("")[2], "c done");
}

#[test]
fn a_crash_with_two_live_sessions_stops_both_and_starts_them_again() {
    let f = fixture("crash", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let mut driver = Command::new(env!("CARGO_BIN_EXE_pdd"))
        .arg("run")
        .current_dir(&f.repo)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let pids = || fs::read_to_string(f.notes.join("pids")).unwrap_or_default().lines().map(String::from).collect::<Vec<_>>();
    let until = Instant::now() + Duration::from_secs(20);
    while pids().len() < 2 {
        assert!(Instant::now() < until, "the two sessions start");
        std::thread::sleep(Duration::from_millis(20));
    }
    driver.kill().unwrap();
    driver.wait().unwrap();
    let old = pids();
    let alive = |pid: &String| {
        let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
        let stat = String::from_utf8_lossy(&out.stdout).trim().to_string();
        !stat.is_empty() && !stat.starts_with('Z')
    };
    assert!(old.iter().all(alive), "a session outlives the driver");
    fs::remove_file(f.repo.join("plan/lock")).unwrap();
    assert_eq!(f.run("a=meet b=meet"), ["a done", "b done"]);
    assert!(!old.iter().any(alive));
    assert_eq!(f.log_types().iter().filter(|t| *t == "old-session-stopped").count(), 2);
    assert_eq!((f.state("a").unwrap(), f.state("b").unwrap()), ("Done".into(), "Done".into()));
}

#[test]
fn operations_that_hold_what_the_other_one_needs_are_named_as_a_circle() {
    let f = fixture("held-circle", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run("a=block b=block"), ["a blocked", "b blocked"]);
    f.edit(&[("a", &[], &["b.txt"], &["a.txt"]), ("b", &[], &["a.txt"], &["b.txt"])]);
    f.answer("a");
    f.answer("b");
    let end = f.try_run("").unwrap();
    assert!(end.operations.iter().all(|(_, e)| matches!(e, RunEnd::Waiting(_))), "{end:?}");
    assert_eq!(end.circles, [["a", "b"]]);
}

#[test]
fn a_started_operation_that_gets_a_new_predecessor_starts_again_from_the_merged_work() {
    let f = fixture("new-predecessor", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run("a=block"), ["a blocked", "b done"]);
    f.edit(&[("a", &["b"], &[], &["a.txt"])]);
    f.answer("a");
    assert_eq!(f.run("")[1], "a waits for b: it is Done and waits for your merge");
    f.merge("b");
    assert_eq!(f.run(""), ["b merged", "a done"]);
    let work = load_record(&f.repo, "a").unwrap().unwrap().worktree.unwrap();
    assert!(Path::new(&work).join("b.txt").exists());
    assert!(f.log_types().contains(&"start-again".to_string()));
}

#[test]
fn an_operation_whose_file_left_the_plan_still_holds_its_files() {
    let f = fixture("left", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &["a.txt"], &["b.txt"])]);
    f.run("a=block");
    git(&f.repo, &["rm", "-q", "plan/operations/a.toml"]);
    git(&f.repo, &["commit", "-qm", "drop a"]);
    let ends = f.run("");
    assert!(ends[0].starts_with("b waits for a:") && ends[0].contains("no longer in the plan"), "{ends:?}");
}

#[test]
fn a_file_that_leaves_the_outputs_stays_held_until_the_merge() {
    let f = fixture("shrinks", 1, &[("a", &[], &[], &["a.txt", "x.txt"]), ("b", &[], &[], &["b.txt", "x.txt"])]);
    f.run("a=block");
    f.edit(&[("a", &[], &[], &["a.txt"])]);
    f.answer("a");
    let ends = f.run("");
    assert_eq!(ends[0], "a done");
    assert!(ends[1].contains("it may change x.txt, and this one may change x.txt"), "{ends:?}");
}

#[test]
fn the_command_reports_the_whole_plan_and_says_when_nobody_reviewed() {
    let f = fixture("command", 2, &[("a", &[], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"])]);
    let text = fs::read_to_string(f.repo.join("pdd.toml")).unwrap().replace("a=hang b=hang", "");
    fs::write(f.repo.join("pdd.toml"), text).unwrap();
    git(&f.repo, &["rm", "-q", ".claude/agents/reviewer.md"]);
    git(&f.repo, &["commit", "-qam", "no reviewer"]);
    let run = || {
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("run").current_dir(&f.repo).output().unwrap();
        (out.status.code().unwrap(), serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap())
    };
    let (code, json) = run();
    assert_eq!(code, 3, "{json}");
    assert_eq!(json["operations"][0]["end"], "done");
    assert!(json["operations"][0]["warning"].as_str().unwrap().contains("NOBODY REVIEWED"));
    assert_eq!(json["operations"][1]["waits"][0]["for"], "a");
    f.merge("a");
    let (_, json) = run();
    assert_eq!((&json["operations"][0]["end"], &json["operations"][1]["end"]), (&"merged".into(), &"done".into()));
}
