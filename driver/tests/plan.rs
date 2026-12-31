//! A run of the whole plan with a stub in place of `claude` (proposal 0011): several sessions at once, what waits for
//! what, a session that changes the driver's files while another one runs, and a crash with two live sessions.
//!
//! The gate `no-no` fails when a text file of the candidate holds the line "no". The stub writes "yes" to `<id>.txt`.

use pdd_driver::cancel_and_reopen::{cancel, reopen, Change, Reach};
use pdd_driver::config::{load, Place};
use pdd_driver::operation::{load_record, RunEnd, Settings};
use pdd_driver::receipts::{append_record, read_log, verify_log};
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
        "[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = \"UTC\"\n[review]\nmax_deferral_days = 30\n[pool]\nsessions = {sessions}\n\
         [worker]\ncommand = [\"sh\", \"{}\", \"{}\", \"a=hang b=hang\"]\ntimeout_seconds = 60\n",
        stub.display(), notes.display(),
    )).unwrap();
    fs::write(
        repo.join(".pdd/gates/no-no.toml"),
        "name = \"no-no\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"if grep -qx no *.txt; then exit 1; fi\"]\ninputs = []\n\
         negative_controls = [\"says-no\"]\n",
    )
    .unwrap();
    fs::write(repo.join(".pdd/controls/no-no/says-no/x.txt"), "no\n").unwrap();
    fs::write(repo.join("start.txt"), "start\n").unwrap();
    fs::write(repo.join(".claude/agents/reviewer.md"), "You are the reviewer.\n").unwrap();
    fs::write(repo.join(".claude/agents/implementer.md"), "You are the implementer.\n").unwrap();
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
        Settings {
            worker_command: command,
            worker_timeout: Duration::from_secs(20),
            place: Place::Here,
            gate_timeout,
            model: "stub".into(),
        }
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
        self.sessions()
            .iter()
            .map(|l| {
                now += if l.starts_with('+') { 1 } else { -1 };
                now
            })
            .max()
            .unwrap_or(0)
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

    /// Answer the open block, and return what `pdd answer` says.
    fn answer(&self, op: &str) -> String {
        let block = load_record(&self.repo, op).unwrap().unwrap().phase;
        let file = self.notes.join("answer.toml");
        fs::write(&file, format!("operation = \"{op}\"\nblock = {block}\ntext = \"Go on.\"\n")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("answer").args([&file, &self.repo]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        String::from_utf8(out.stdout).unwrap()
    }

    /// Run the plan, and do `meanwhile` when `op` is Blocked and the run still goes on.
    fn run_and_meanwhile(&self, modes: &str, op: &str, meanwhile: impl FnOnce()) -> PlanEnd {
        std::thread::scope(|s| {
            let run = s.spawn(|| self.try_run(modes).unwrap());
            let start = Instant::now();
            while self.state(op).as_deref() != Some("Blocked") {
                assert!(start.elapsed() < Duration::from_secs(20), "{op} never blocked");
                std::thread::sleep(Duration::from_millis(20));
            }
            meanwhile();
            run.join().unwrap()
        })
    }

    /// `pdd questions`: how many wait, how many come later, and the text of the page.
    fn questions(&self, name: &str) -> (u64, u64, String) {
        let dir = self.notes.join(name);
        let out = Command::new(env!("CARGO_BIN_EXE_pdd"))
            .arg("questions")
            .arg(&dir)
            .current_dir(&self.repo)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let count = |name: &str| json[name].as_u64().unwrap_or(0);
        (
            count("questions"),
            count("on_the_next_page"),
            fs::read_to_string(dir.join("questions.toml")).unwrap_or_default(),
        )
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
        RunEnd::Part { of, .. } => format!("part of {of}"),
        RunEnd::Blocked { .. } => "blocked".into(),
        RunEnd::Waiting(w) => {
            let each: Vec<String> = w.iter().map(|w| format!("{}: {}", w.operation, w.why)).collect();
            format!("waits for {}", each.join(" | "))
        }
        RunEnd::NoChange { .. } => "changed nothing".into(),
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
        assert_eq!(f.run("a=slow b=slow c=slow d=slow review=slow"), ["a done", "b done", "c done", "d done"]);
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
    assert_eq!(
        f.run("")[1],
        "b waits for a: it may change a.txt, and this one reads a.txt; it is Done and waits for your merge"
    );
    let f = fixture("is-read", 2, &[("a", &[], &["b.txt"], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(
        f.run("")[1],
        "b waits for a: it reads b.txt, and this one may change b.txt; it is Done and waits for your merge"
    );
    let f = fixture("both-read", 2, &[("a", &[], &["start.txt"], &["a.txt"]), ("b", &[], &["start.txt"], &["b.txt"])]);
    assert_eq!(f.run("a=meet b=meet"), ["a done", "b done"]);
}

#[test]
fn a_plan_with_an_unknown_predecessor_or_a_circle_starts_nothing() {
    let f = fixture("unknown", 2, &[("a", &["x"], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let why = f.try_run("").unwrap_err();
    assert!(why.contains("'a' waits for 'x', which is not in the plan"), "{why}");
    let f = fixture(
        "circle",
        2,
        &[("a", &["b"], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])],
    );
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
fn an_answer_during_a_run_starts_the_blocked_operation_again_in_the_same_run() {
    let f = fixture("answer-during", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    // The first session of a asks, and the next one works. The one of b is there all the time.
    let end = f.run_and_meanwhile("a=ask-once b=long", "a", || {
        let said = f.answer("a");
        assert!(said.contains("left for the run"), "{said}");
    });
    let ends: Vec<String> = end.operations.iter().map(|(n, e)| format!("{n} {}", words(e))).collect();
    assert_eq!(ends, ["a done", "b done"], "the answer does not count as a change by a session");
    assert_eq!(end.answers.len(), 1);
    assert_eq!((end.answers[0].operation.as_str(), end.answers[0].text.as_str()), ("a", "Go on."));
    assert_eq!(end.answers[0].not_taken, None);
    // It did not wait for b: its second session started before the session of b ended.
    let sessions = f.sessions();
    let place = |line: &str| sessions.iter().rposition(|l| l == line).unwrap();
    assert!(place("+a implementer") < place("-b implementer"), "{sessions:?}");
    assert_eq!(fs::read_dir(f.repo.join("plan/answers")).unwrap().count(), 0);
    assert!(verify_log(&f.repo.join("plan/events.jsonl")).unwrap());
}

#[test]
fn a_wrong_answer_during_a_run_changes_nothing() {
    let f = fixture("wrong-during", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let end = f.run_and_meanwhile("a=block b=long", "a", || {
        // `pdd answer` refuses an empty text itself, so write what someone else could write.
        fs::create_dir_all(f.repo.join("plan/answers")).unwrap();
        fs::write(f.repo.join("plan/answers/a.json"), r#"{"operation":"a","block":3,"text":" "}"#).unwrap();
        fs::write(f.repo.join("plan/answers/b.json"), r#"{"operation":"b","block":2,"text":"x"}"#).unwrap();
        fs::write(f.repo.join("plan/answers/c.json"), "no JSON").unwrap();
    });
    assert_eq!(words(&end.operations[0].1), "blocked");
    assert_eq!(words(&end.operations[1].1), "done", "the work of the others counts");
    let why: Vec<&str> = end.answers.iter().map(|a| a.not_taken.as_deref().unwrap()).collect();
    assert!(
        why[0].contains("needs a text") && why[1].contains("not Blocked") && why[2].contains("no answer"),
        "{why:?}"
    );
    assert_eq!(f.log_types().iter().filter(|t| *t == "answer-not-taken").count(), 3);
}

#[test]
fn an_answer_that_a_run_did_not_take_counts_in_the_next_run() {
    let f = fixture("left-answer", 1, &[("a", &[], &[], &["a.txt"])]);
    assert_eq!(f.run("a=block"), ["a blocked"]);
    // A driver that holds the lock and crashes.
    fs::write(f.repo.join("plan/lock"), "").unwrap();
    assert!(f.answer("a").contains("left for the run"));
    assert_eq!(f.state("a").unwrap(), "Blocked");
    fs::remove_file(f.repo.join("plan/lock")).unwrap();
    let end = f.try_run("").unwrap();
    assert_eq!(words(&end.operations[0].1), "done");
    assert_eq!(end.answers.len(), 1);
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
    let start = Instant::now();
    let ends = f.run("a=tamper b=hang");
    assert!(start.elapsed() < Duration::from_secs(10), "the driver stops the other session at once");
    assert_eq!(ends[..2], ["a blocked", "b blocked"]);
    assert!(ends[2].contains("starts nothing new") && ends[2].contains("plan/extra"), "{ends:?}");
    assert!(!f.sessions().iter().any(|l| l.contains("+c")), "c started nothing");
    // The next run starts with the owner's eyes on the blocks, and the untouched operation goes on.
    assert_eq!(f.run("")[2], "c done");
}

/// Whether the process still runs.
fn alive(pid: &String) -> bool {
    let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
    let stat = String::from_utf8_lossy(&out.stdout).trim().to_string();
    !stat.is_empty() && !stat.starts_with('Z')
}

/// Run `pdd run` with the command of `pdd.toml`, kill it when `count` processes wrote their id to the notes, and return
/// the ids.
fn crash(f: &Fixture, count: usize) -> Vec<String> {
    let mut driver =
        Command::new(env!("CARGO_BIN_EXE_pdd")).arg("run").current_dir(&f.repo).stdout(Stdio::null()).spawn().unwrap();
    let pids =
        || fs::read_to_string(f.notes.join("pids")).unwrap_or_default().lines().map(String::from).collect::<Vec<_>>();
    let until = Instant::now() + Duration::from_secs(20);
    while pids().len() < count {
        assert!(Instant::now() < until, "the processes start");
        std::thread::sleep(Duration::from_millis(20));
    }
    driver.kill().unwrap();
    driver.wait().unwrap();
    let old = pids();
    assert!(old.iter().all(alive), "a session or a gate outlives the driver");
    fs::remove_file(f.repo.join("plan/lock")).unwrap();
    old
}

#[test]
fn a_crash_with_two_live_sessions_stops_both_and_starts_them_again() {
    let f = fixture("crash", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let old = crash(&f, 2);
    assert_eq!(f.run("a=meet b=meet"), ["a done", "b done"]);
    assert!(!old.iter().any(alive));
    assert_eq!(f.log_types().iter().filter(|t| *t == "old-process-stopped").count(), 2);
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
    assert_eq!(ends[1], "a blocked", "the owner still sees it");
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
    let text = fs::read_to_string(f.repo.join("pdd.toml"))
        .unwrap()
        .replace("a=hang b=hang", "")
        .replace("[review]", "[review]\nreviewer = false");
    fs::write(f.repo.join("pdd.toml"), text).unwrap();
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

/// Replace a text in a file of the repository and commit it.
fn replace(f: &Fixture, path: &str, old: &str, new: &str) {
    let text = fs::read_to_string(f.repo.join(path)).unwrap();
    assert!(text.contains(old), "{path}: {text}");
    fs::write(f.repo.join(path), text.replace(old, new)).unwrap();
    git(&f.repo, &["commit", "-qam", "replace"]);
}

#[test]
fn a_crash_during_a_review_or_a_gate_stops_the_process_that_it_left() {
    let f = fixture("crash-review", 1, &[("a", &[], &[], &["a.txt"])]);
    replace(&f, "pdd.toml", "a=hang b=hang", "review=hang");
    let old = crash(&f, 1);
    assert_eq!(f.run(""), ["a done"]);
    assert!(!old.iter().any(alive));

    let f = fixture("crash-gate", 1, &[("a", &[], &[], &["a.txt"])]);
    replace(&f, "pdd.toml", "a=hang b=hang", "");
    let hang = format!("\"echo $$ >> {}/pids; sleep 60; if", f.notes.display());
    replace(&f, ".pdd/gates/no-no.toml", "\"if", &hang);
    let old = crash(&f, 1);
    replace(&f, ".pdd/gates/no-no.toml", &hang, "\"if");
    assert_eq!(f.run(""), ["a done"]);
    assert!(!old.iter().any(alive));
}

#[test]
fn gates_of_two_operations_run_one_at_a_time() {
    let f = fixture("gates", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let file = f.notes.join("sessions").display().to_string();
    let timed = format!("\"echo +gate >> {file}; sleep 0.3; echo -gate >> {file}; if");
    replace(&f, ".pdd/gates/no-no.toml", "\"if", &timed);
    assert_eq!(f.run("a=meet b=meet"), ["a done", "b done"]);
    let gates: Vec<String> = f.sessions().into_iter().filter(|l| l.ends_with("gate")).collect();
    // Two candidates, and the control once: the second run takes its result from the first.
    assert_eq!(gates, ["+gate", "-gate"].repeat(3));
}

#[test]
fn a_session_that_starts_again_after_a_crash_holds_the_files_that_the_owner_added() {
    let f = fixture("crash-then-edit", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &["a.txt"], &["b.txt"])]);
    crash(&f, 1);
    f.edit(&[("a", &[], &[], &["a.txt", "shared.txt"]), ("b", &[], &[], &["b.txt", "shared.txt"])]);
    let ends = f.run("");
    assert_eq!(ends[0], "a done");
    assert!(ends[1].starts_with("b waits for a: it may change shared.txt"), "{ends:?}");
}

#[test]
fn a_started_operation_that_must_wait_for_another_one_frees_the_files_that_it_needs() {
    let f = fixture("frees", 2, &[("a", &[], &[], &["x.txt", "a.txt"]), ("b", &[], &[], &["b.txt", "x.txt"])]);
    assert_eq!(f.run("a=block")[0], "a blocked");
    f.edit(&[("a", &["b"], &[], &["x.txt", "a.txt"])]);
    assert_eq!(f.run(""), ["b done", "a blocked"]);
    f.answer("a");
    f.merge("b");
    assert_eq!(f.run(""), ["b merged", "a done"]);
}

#[test]
fn a_cleanup_by_git_is_no_change_by_a_session() {
    let f = fixture("cleanup", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run("a=cleanup b=slow"), ["a done", "b done"]);
}

#[test]
fn a_repository_that_ignores_nothing_gives_no_false_alarm() {
    let ops: [Op; 3] = [("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])];
    let f = fixture("ignores-nothing", 2, &ops);
    fs::write(f.repo.join(".gitignore"), "").unwrap();
    git(&f.repo, &["commit", "-qam", "ignore nothing"]);
    assert_eq!(f.run("b=long c=block"), ["a done", "b done", "c blocked"]);
}

#[test]
fn a_new_file_in_the_main_checkout_is_a_change_from_outside() {
    let f = fixture("stray", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    assert_eq!(f.run("a=stray b=long"), ["a blocked", "b blocked"]);
}

#[test]
fn a_lock_of_a_killed_git_command_does_not_stop_the_operation_for_ever() {
    let f = fixture("lock", 1, &[("a", &[], &[], &["a.txt"])]);
    assert_eq!(f.run("a=lock"), ["a done"]);
}

#[test]
fn a_record_without_held_files_or_a_forged_one_still_protects_its_files() {
    let ops: [Op; 3] = [("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"]), ("c", &[], &["b.txt"], &["c.txt"])];
    let f = fixture("forged", 1, &ops);
    f.run("a=block");
    f.answer("a");
    let ends = f.run("a=forge");
    assert_eq!(ends[..2], ["a blocked", "b done"]);
    let mut b = load_record(&f.repo, "b").unwrap().unwrap();
    assert_eq!(b.held.unwrap().outputs, ["b.txt"], "the driver wrote the true record again");
    // An older driver stored no held files.
    b.held = None;
    pdd_driver::operation::store_record(&f.repo, &b).unwrap();
    assert!(f.run("")[2].starts_with("c waits for b"));
}

#[test]
fn an_operation_that_changes_nothing_and_that_nobody_reviews_is_not_reported_as_merged() {
    let f = fixture("nothing", 1, &[("a", &[], &[], &["a.txt"])]);
    let text = fs::read_to_string(f.repo.join("pdd.toml")).unwrap().replace("[review]", "[review]\nreviewer = false");
    fs::write(f.repo.join("pdd.toml"), text).unwrap();
    git(&f.repo, &["commit", "-qam", "no reviewer"]);
    let end = f.try_run("a=nothing").unwrap().operations.pop().unwrap().1;
    assert!(matches!(end, RunEnd::NoChange { no_reviewer: Some(_) }), "{end:?}");
}

#[test]
fn a_step_that_two_crashes_repeated_in_the_log_does_not_stop_the_plan() {
    let f = fixture("repeated-step", 1, &[("a", &[], &[], &["a.txt"])]);
    fs::create_dir_all(f.repo.join("plan/ops")).unwrap();
    for (state, phase) in [("Ready", 1), ("Running", 2), ("Running", 2)] {
        let step = serde_json::json!({
            "type": "event", "operation": "a", "outcome": "stepped", "state": state, "phase": phase,
        });
        append_record(&f.repo.join("plan/events.jsonl"), &step).unwrap();
    }
    let record = serde_json::json!({
        "operation": "a", "kind": "code", "state": "Ready", "retries_left": 0, "blocks": 0, "phase": 1,
        "failure_log": null, "worktree": null, "base": null, "pending": null,
    });
    fs::write(f.repo.join("plan/ops/a.json"), record.to_string()).unwrap();
    assert_eq!(f.run(""), ["a done"]);
}

// ---------------------------------------------------------------- Cancel and reopen (decision 0010)

fn strings(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// Every reopened operation starts over from the base branch.
fn reach(reopened: &[&str], cancelled: &[&str]) -> Reach {
    Reach { reopened: strings(reopened), cancelled: strings(cancelled), start_over: strings(reopened) }
}

impl Fixture {
    fn cancel(&self, names: &[&str]) -> Result<Change, String> {
        cancel(&self.repo, &strings(names))
    }

    fn reopen(&self, names: &[&str]) -> Result<Change, String> {
        reopen(&self.repo, &strings(names), "It must say more.")
    }

    fn brief(&self, op: &str) -> String {
        let work = load_record(&self.repo, op).unwrap().unwrap().worktree.unwrap();
        fs::read_to_string(Path::new(&work).join(".pdd/brief.json")).unwrap()
    }
}

/// `a`, then `b` after it, then `c` after `b`, and `d` alone.
const CHAIN: [Op; 4] = [
    ("a", &[], &[], &["a.txt"]),
    ("b", &["a"], &[], &["b.txt"]),
    ("c", &["b"], &[], &["c.txt"]),
    ("d", &[], &[], &["d.txt"]),
];

#[test]
fn a_cancel_names_everything_that_waits_and_then_frees_the_files() {
    let f = fixture("cancel", 1, &[CHAIN[0], CHAIN[1], CHAIN[2], ("d", &[], &["a.txt"], &["d.txt"])]);
    assert_eq!(f.run("a=block")[0], "a blocked");
    let work = load_record(&f.repo, "a").unwrap().unwrap().worktree.unwrap();
    let must = Ok(Change::MustName(reach(&[], &["a", "b", "c"])));
    assert_eq!(f.cancel(&["a"]), must);
    assert_eq!(f.cancel(&["a", "b", "c", "d"]), must, "one name too many is a mistake too");
    assert_eq!((f.state("a").unwrap(), f.state("b")), ("Blocked".into(), None), "nothing changed");

    assert_eq!(f.cancel(&["a", "c", "b"]), Ok(Change::Made(reach(&[], &["a", "b", "c"]))));
    assert!(!Path::new(&work).exists());
    // d reads a.txt, which a held.
    assert_eq!(f.run(""), ["a Cancelled", "b Cancelled", "c Cancelled", "d done"]);
    assert!(f.cancel(&["a"]).unwrap_err().contains("already"));
}

#[test]
fn a_cancel_stops_at_an_operation_that_is_done_and_refuses_one_that_is_merged() {
    let f = fixture("cancel-done", 1, &CHAIN);
    f.run("");
    f.merge("a");
    assert_eq!(f.run("")[1], "b done");
    assert!(f.cancel(&["a"]).unwrap_err().contains("merged"));
    f.merge("b");
    f.run("");
    // Now a merged b and a Done c are behind a. Take a back to an open state, so that it can be cancelled.
    assert_eq!(f.reopen(&["a", "b", "c"]), Ok(Change::Made(reach(&["a", "b", "c"], &[]))));
    assert_eq!(f.run("")[0], "a done");
    f.merge("a");
    assert_eq!(f.run("")[1], "b done");
    f.edit(&[("a", &[], &[], &["a.txt"]), ("d", &["b"], &[], &["d.txt"])]);
    assert_eq!(f.cancel(&["b", "c"]), Ok(Change::Made(reach(&[], &["b", "c"]))), "d is Done, so it stays");
    assert_eq!(f.state("d").unwrap(), "Done");
}

#[test]
fn a_new_operation_that_waits_for_a_cancelled_one_is_refused() {
    let f = fixture("after-cancelled", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    f.cancel(&["a"]).unwrap();
    f.edit(&[("b", &["a"], &[], &["b.txt"])]);
    let why = f.try_run("").unwrap_err();
    assert!(why.contains("'b' waits for 'a', which is Cancelled"), "{why}");
    assert!(f.sessions().is_empty());
}

#[test]
fn a_done_operation_that_is_reopened_before_its_merge_goes_on_with_its_branch() {
    let f = fixture("reopen-open", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &["a.txt"], &["b.txt"])]);
    f.run("");
    let old = load_record(&f.repo, "a").unwrap().unwrap();
    assert_eq!(f.reopen(&["a"]), Ok(Change::Made(Reach { start_over: vec![], ..reach(&["a"], &[]) })));
    assert_eq!(
        f.run(""),
        ["a done", "b waits for a: it may change a.txt, and this one reads a.txt; it is Done and waits for your merge"]
    );
    assert!(f.brief("a").contains("It must say more."));
    let new = load_record(&f.repo, "a").unwrap().unwrap();
    assert_eq!((&new.base, new.held_since), (&old.base, old.held_since));
    assert!(new.phase > old.phase);
}

#[test]
fn a_reopen_sends_everything_behind_it_back_to_wait_for_the_new_version() {
    let f = fixture("reopen-chain", 1, &CHAIN);
    f.run("");
    f.merge("a");
    f.run("b=block");
    assert_eq!(f.state("b").unwrap(), "Blocked");
    assert_eq!(f.reopen(&["a"]), Ok(Change::MustName(reach(&["a", "b"], &[]))), "c has no work");
    assert_eq!(f.state("a").unwrap(), "Done");
    assert_eq!(f.reopen(&["a", "b"]), Ok(Change::Made(reach(&["a", "b"], &[]))));
    // The driver answered the block of b itself, and b gave up its files.
    let b = load_record(&f.repo, "b").unwrap().unwrap();
    assert_eq!((b.state.as_str(), b.base, b.held), ("Ready", None, None));
    assert_eq!(f.run("")[..2], ["a done", "b waits for a: it is Done and waits for your merge"]);
    f.merge("a");
    assert_eq!(f.run("")[..2], ["a merged", "b done"]);
}

#[test]
fn a_reopened_operation_reserves_its_files_against_new_ones_only() {
    let ops: [Op; 3] =
        [("a", &[], &[], &["a.txt", "x.txt"]), ("b", &["z"], &[], &["b.txt", "x.txt"]), ("z", &[], &[], &["z.txt"])];
    let f = fixture("reserve", 1, &ops);
    f.run("");
    f.merge("a");
    f.merge("z");
    // b took x.txt after the merge of a, so it is earlier than the reservation: a waits, and b goes on.
    assert_eq!(f.run("b=block")[2], "b blocked");
    f.reopen(&["a"]).unwrap();
    f.answer("b");
    let ends = f.run("");
    assert!(ends[0].starts_with("a waits for b:") && ends[2] == "b done", "{ends:?}");
    f.merge("b");
    // Now a new operation that comes first by name must wait for the reservation, also before a starts.
    write_operation(&f.repo, &("0", &[], &[], &["0.txt", "x.txt"]));
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "a new one"]);
    let ends = f.run("a=block");
    assert!(ends[0].starts_with("0 waits for a:") && ends[1] == "a blocked", "{ends:?}");
}

#[test]
fn a_reopen_cancels_what_can_never_start_again() {
    // c waits for a and x. It is Done, so it survives the cancel of x, but not a reopen of a. e waits for c.
    let ops: [Op; 4] = [
        ("a", &[], &[], &["a.txt"]),
        ("c", &["a", "x"], &[], &["c.txt"]),
        ("e", &["c"], &[], &["e.txt"]),
        ("x", &[], &[], &["x.txt"]),
    ];
    let f = fixture("reopen-cancels", 1, &ops);
    f.run("");
    f.merge("a");
    f.edit(&[("c", &["a"], &[], &["c.txt"])]);
    f.run("");
    f.edit(&[("c", &["a", "x"], &[], &["c.txt"])]);
    assert_eq!(f.cancel(&["x"]), Ok(Change::Made(reach(&[], &["x"]))));
    assert!(f.reopen(&["c"]).unwrap_err().contains("waits for 'x', which is Cancelled"));
    assert_eq!(f.reopen(&["a"]), Ok(Change::MustName(reach(&["a"], &["c", "e"]))));
    assert_eq!(f.reopen(&["a", "c", "e"]), Ok(Change::Made(reach(&["a"], &["c", "e"]))));
    assert_eq!(f.run(""), ["a done", "x Cancelled", "c Cancelled", "e Cancelled"]);
}

#[test]
fn only_an_operation_that_is_done_reopens_and_only_with_a_reason() {
    let f = fixture("reopen-refused", 1, &[("a", &[], &[], &["a.txt"])]);
    assert!(f.reopen(&["a"]).unwrap_err().contains("is Planned"));
    assert!(f.reopen(&["b"]).unwrap_err().contains("not in the commit HEAD"));
    f.run("");
    assert!(reopen(&f.repo, &strings(&["a"]), " ").unwrap_err().contains("say why"));
    assert_eq!(f.state("a").unwrap(), "Done");
}

#[test]
fn the_commands_say_what_to_type_to_confirm() {
    let f = fixture("confirm", 1, &CHAIN);
    let pdd = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(args).current_dir(&f.repo).output().unwrap();
        (out.status.code().unwrap(), serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap_or_default())
    };
    let (code, json) = pdd(&["cancel", "b"]);
    assert_eq!((code, json["next"].as_str().unwrap()), (1, "pdd cancel b c"));
    assert_eq!(pdd(&["cancel", "b", "c"]).0, 0);
    f.run("");
    assert_eq!(pdd(&["reopen", "a", "--why", "More."]).0, 0);
    f.run("");
    f.merge("a");
    f.edit(&[("d", &["a"], &[], &["d.txt"])]);
    f.run("");
    let (code, json) = pdd(&["reopen", "a", "--why", "It's $wrong."]);
    assert_eq!((code, json["next"].as_str().unwrap()), (1, r"pdd reopen a d --why 'It'\''s $wrong.'"));
    assert_eq!(json["would_start_over_from_the_base_branch"], serde_json::json!(["a", "d"]));
    assert_eq!(pdd(&["reopen", "a"]).0, 2);
}

/// The commit that git finds for `rev` in the main checkout.
fn commit_of(f: &Fixture, rev: &str) -> String {
    let out = Command::new("git").args(["rev-parse", rev]).current_dir(&f.repo).output().unwrap();
    String::from_utf8(out.stdout).unwrap().trim().into()
}

#[test]
fn a_reservation_ends_when_the_owner_puts_an_unfinished_operation_before_it() {
    let f = fixture("give-up", 1, &[("r", &[], &[], &["r.txt"])]);
    f.run("");
    f.merge("r");
    f.reopen(&["r"]).unwrap();
    assert!(load_record(&f.repo, "r").unwrap().unwrap().held.is_some());
    write_operation(&f.repo, &("p", &[], &[], &["p.txt", "r.txt"]));
    write_operation(&f.repo, &("r", &["p"], &[], &["r.txt"]));
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "p goes first"]);
    let end = f.try_run("").unwrap();
    assert!(end.circles.is_empty() && matches!(end.operations[0].1, RunEnd::Done { .. }), "{end:?}");
    assert_eq!(load_record(&f.repo, "r").unwrap().unwrap().held, None);
    f.merge("p");
    assert_eq!(f.run(""), ["p merged", "r done"]);
}

#[test]
fn a_reservation_ends_when_an_operation_before_it_is_reopened() {
    let f = fixture("give-up-reopen", 1, &CHAIN[..2]);
    f.run("");
    f.merge("a");
    f.run("");
    f.merge("b");
    f.reopen(&["b"]).unwrap();
    assert!(load_record(&f.repo, "b").unwrap().unwrap().held.is_some());
    assert_eq!(f.reopen(&["a"]), Ok(Change::MustName(reach(&["a", "b"], &[]))), "b gives up a reservation");
    f.reopen(&["a", "b"]).unwrap();
    assert_eq!(load_record(&f.repo, "b").unwrap().unwrap().held, None);
    // b waits, so nothing reserves for it.
    assert_eq!(f.run("")[0], "a done");
    assert_eq!(load_record(&f.repo, "b").unwrap().unwrap().held, None);
}

#[test]
fn an_operation_that_reopens_while_something_before_it_is_unfinished_reserves_later() {
    let f = fixture("reserve-later", 1, &[("p", &[], &[], &["p.txt"]), ("r", &[], &[], &["r.txt"])]);
    f.run("p=block");
    f.merge("r");
    f.edit(&[("r", &["p"], &[], &["r.txt"])]);
    f.reopen(&["r"]).unwrap();
    assert_eq!(load_record(&f.repo, "r").unwrap().unwrap().held, None);
    f.answer("p");
    assert_eq!(f.run("")[0], "p done");
    assert_eq!(load_record(&f.repo, "r").unwrap().unwrap().held, None);
    f.merge("p");
    // Now it reserves, before the session of 0 can take the file.
    write_operation(&f.repo, &("0", &[], &[], &["0.txt", "r.txt"]));
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "a new one"]);
    let ends = f.run("r=block");
    assert!(ends[0].starts_with("0 waits for r:") && ends[2] == "r blocked", "{ends:?}");
}

#[test]
fn an_operation_that_starts_again_keeps_its_age_beside_a_reservation() {
    let ops: [Op; 3] =
        [("r", &[], &[], &["r.txt", "f.txt"]), ("x", &[], &[], &["x.txt", "f.txt"]), ("z", &[], &[], &["z.txt"])];
    let f = fixture("age", 1, &ops);
    f.run("");
    f.merge("r");
    f.run("x=block");
    f.reopen(&["r"]).unwrap();
    let age = load_record(&f.repo, "x").unwrap().unwrap().held_since;
    // x now needs a file whose new version its base commit does not have, so it starts again from the base branch.
    f.edit(&[("x", &[], &[], &["x.txt", "f.txt", "z.txt"])]);
    f.merge("z");
    f.answer("x");
    let end = f.try_run("").unwrap();
    assert!(end.circles.is_empty(), "{end:?}");
    let x = load_record(&f.repo, "x").unwrap().unwrap();
    assert_eq!((x.state.as_str(), x.held_since), ("Done", age));
    f.merge("x");
    assert_eq!(f.run("")[0], "r done");
}

#[test]
fn a_reopened_operation_starts_from_the_base_branch_and_keeps_its_reason_after_an_answer() {
    let f = fixture("reason", 1, &[CHAIN[0]]);
    f.run("");
    f.merge("a");
    let head = commit_of(&f, "HEAD");
    f.reopen(&["a"]).unwrap();
    assert_eq!(f.run("a=block"), ["a blocked"]);
    assert_eq!(load_record(&f.repo, "a").unwrap().unwrap().base, Some(head));
    f.answer("a");
    f.run("");
    let brief = f.brief("a");
    assert!(brief.contains("It must say more.") && brief.contains("Go on."), "{brief}");
}

#[test]
fn an_unmerged_operation_that_now_waits_for_another_one_starts_over_when_it_reopens() {
    let f = fixture("reopen-edited", 1, &[("a", &[], &[], &["a.txt"]), ("p", &[], &[], &["p.txt"])]);
    f.run("p=block");
    f.edit(&[("a", &["p"], &[], &["a.txt"])]);
    assert_eq!(f.reopen(&["a"]), Ok(Change::Made(reach(&["a"], &[]))));
    let a = load_record(&f.repo, "a").unwrap().unwrap();
    assert_eq!((a.base, a.last_commit, a.held), (None, None, None));
}

#[test]
fn a_redone_operation_reads_why_and_keeps_the_answer_of_the_owner() {
    let f = fixture("redone", 1, &CHAIN[..2]);
    f.run("");
    f.merge("a");
    f.run("b=block");
    f.answer("b");
    f.run("");
    f.reopen(&["a", "b"]).unwrap();
    f.run("");
    f.merge("a");
    assert_eq!(f.run("")[1], "b done");
    let brief = f.brief("b");
    assert!(brief.contains("'a' is reopened, so the earlier work was dropped") && brief.contains("Go on."), "{brief}");
}

#[test]
fn a_cancel_stops_a_session_that_a_crash_left_and_git_forgets_its_worktree() {
    let f = fixture("cancel-live", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let old = crash(&f, 2);
    let branch = load_record(&f.repo, "a").unwrap().map(|r| format!("pdd/a/{}", r.phase)).unwrap();
    f.cancel(&["a"]).unwrap();
    assert!(!old.iter().any(alive));
    assert_eq!(commit_of(&f, &branch).len(), 40, "the branch stays");
    git(&f.repo, &["branch", "-q", "-D", &branch]);
}

#[test]
fn the_older_one_of_two_reservations_goes_first() {
    let f =
        fixture("two-reservations", 1, &[("a", &[], &[], &["a.txt", "x.txt"]), ("m", &[], &[], &["m.txt", "x.txt"])]);
    f.run("");
    f.merge("a");
    f.run("");
    f.merge("m");
    f.reopen(&["m"]).unwrap();
    f.reopen(&["a"]).unwrap();
    // a comes first by name, but m reserved x.txt earlier.
    let ends = f.run("m=block");
    assert!(ends[0].starts_with("a waits for m:") && ends[1] == "m blocked", "{ends:?}");
}

#[test]
fn a_gate_that_nobody_committed_stops_the_run_before_any_session() {
    let f = fixture("gate-not-committed", 1, &[("a", &[], &[], &["a.txt"])]);
    let gates = f.repo.join(".pdd/gates");
    let first = fs::read_dir(&gates).unwrap().next().unwrap().unwrap().path();
    let text = fs::read_to_string(&first).unwrap();
    let name = format!("name = \"{}\"", first.file_stem().unwrap().to_str().unwrap());
    assert!(text.contains(&name), "{text}");
    fs::write(gates.join("new.toml"), text.replace(&name, "name = \"new\"")).unwrap();
    let why = f.try_run("").unwrap_err();
    assert!(why.contains(".pdd/gates/new.toml is not in the commit HEAD"), "{why}");
    assert!(!f.notes.join("sessions").exists(), "no session starts");
}

/// Proposal 0013, "Waiting for the owner": the question that stops the most work comes first.
#[test]
fn the_page_asks_first_what_stops_the_most_work_also_through_others() {
    let f = fixture(
        "page-order",
        1,
        &[
            ("a", &[], &[], &["a.txt"]),
            ("b", &[], &[], &["b.txt"]),
            ("c", &["b"], &[], &["c.txt"]),
            ("d", &["c"], &[], &["d.txt"]),
            ("e", &[], &["a.txt"], &["e.txt"]),
        ],
    );
    f.run("a=block b=block");
    let (count, later, page) = f.questions("page");
    assert_eq!((count, later), (2, 0));
    assert!(
        page.contains("2 other tasks wait for this: c, d.") && page.contains("One other task waits for this: e."),
        "{page}"
    );
    assert!(page.find("about-b-block") < page.find("about-a-block"), "{page}");
    f.answer("b");
    assert_eq!(f.questions("answered").0, 1);
}

#[test]
fn a_page_has_at_most_seven_questions() {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let outputs = names.map(|n| [format!("{n}.txt")]);
    let outputs = outputs.each_ref().map(|o| [o[0].as_str()]);
    let operations: Vec<Op> = names.iter().zip(&outputs).map(|(n, o)| (*n, &[][..], &[][..], &o[..])).collect();
    let f = fixture("page-seven", 4, &operations);
    f.run(&names.map(|n| format!("{n}=block")).join(" "));
    let (count, later, page) = f.questions("page");
    assert_eq!((count, later), (7, 1));
    assert!(page.contains("One more comes on the next page"), "{page}");
}

#[test]
fn asking_during_a_run_does_not_disturb_it() {
    let f = fixture("page-during", 2, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let end = f.run_and_meanwhile("a=ask-once b=long", "a", || {
        assert_eq!(f.questions("open").0, 1);
        f.answer("a");
    });
    let ends: Vec<String> = end.operations.iter().map(|(n, e)| format!("{n} {}", words(e))).collect();
    assert_eq!(ends, ["a done", "b done"]);
}

/// Give the project a gate `claims` that runs `script` with `sh`, and return what `pdd claims` prints and its exit code.
fn claims_with(f: &Fixture, script: &str) -> (String, Option<i32>) {
    fs::write(f.repo.join("table.sh"), script).unwrap();
    let gate = "name = \"claims\"\nkinds = [\"driver-code\"]\nwhen = \"every-commit\"\ncost_rank = 9\n\
                command = [\"sh\", \"{base}/table.sh\"]\ninputs = []\nnegative_controls = [\"a-wrong-row\"]\n";
    fs::write(f.repo.join(".pdd/gates/claims.toml"), gate).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("claims").arg(&f.repo).output().unwrap();
    (String::from_utf8(out.stdout).unwrap(), out.status.code())
}

#[test]
fn the_table_of_claims_is_printed_whole_and_a_table_that_is_wrong_is_no_success() {
    let f = fixture("claims", 1, &[]);
    let none = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("claims").arg(&f.repo).output().unwrap();
    assert_eq!(none.status.code(), Some(1));
    assert!(String::from_utf8(none.stdout).unwrap().contains("no gate `claims`"));

    // Longer than what the driver keeps of the output of a gate, and from the files as they are now, without a commit.
    let (table, code) = claims_with(&f, "echo FIRST ROW\nseq 1 5000\npwd\n");
    assert!(table.starts_with("FIRST ROW\n1\n"), "{table:.200}");
    assert!(table.trim_end().ends_with(f.repo.canonicalize().unwrap().to_str().unwrap()));
    assert_eq!(code, Some(0));

    assert_eq!(
        claims_with(&f, "echo 'FAIL  a test is not there'\nexit 1\n"),
        ("FAIL  a test is not there\n".into(), Some(1))
    );
    let (said, code) = claims_with(&f, "exit 7\n");
    assert!(said.contains("gave no result"), "{said}");
    assert_eq!(code, Some(1));
}

// ---------------------------------------------------------------- postponed problems (proposal 0023, section 5)

/// The day that many days from today, as text.
fn in_days(days: i64) -> String {
    let today = jiff::Timestamp::now().to_zoned(jiff::tz::TimeZone::UTC).date();
    today.checked_add(jiff::Span::new().days(days)).unwrap().to_string()
}

impl Fixture {
    /// Postpone the first finding of the open block of `op`, and return what `pdd answer` says and whether it took it.
    fn postpone(&self, op: &str, days: i64, more: &str) -> (String, bool) {
        self.decide(
            op,
            &format!(
                "decision = \"deferred\"\nreason = \"The names come first.\"\ndue = \"{}\"\n{more}",
                in_days(days)
            ),
        )
    }

    fn decide(&self, op: &str, decision: &str) -> (String, bool) {
        let block = load_record(&self.repo, op).unwrap().unwrap().phase;
        let file = self.notes.join("answer.toml");
        fs::write(
            &file,
            format!("operation = \"{op}\"\nblock = {block}\ntext = \"\"\n[[findings]]\nnumber = 1\n{decision}"),
        )
        .unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("answer").args([&file, &self.repo]).output().unwrap();
        (String::from_utf8(out.stdout).unwrap(), out.status.success())
    }

    /// The text of a file in the last commit of `op`, or nothing.
    fn file_of(&self, op: &str, path: &str) -> String {
        let commit = load_record(&self.repo, op).unwrap().unwrap().last_commit.unwrap();
        let out =
            Command::new("git").args(["show", &format!("{commit}:{path}")]).current_dir(&self.repo).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    }

    /// The operations of the worker sessions, in the order of their starts.
    fn workers(&self) -> Vec<String> {
        let starts = |l: String| Some(l.strip_prefix('+')?.strip_suffix(" implementer")?.to_string());
        self.sessions().into_iter().filter_map(starts).collect()
    }
}

/// A plan in which the problem of `a` is postponed by `days`, and its work is merged. `other` is new work with other files.
fn with_postponed(test: &str, days: i64) -> Fixture {
    let f = fixture(test, 1, &[("a", &[], &[], &["a.txt", "a-later-1.txt"])]);
    assert_eq!(f.run("review=finds-1"), ["a blocked"]);
    let (said, taken) = f.postpone("a", days, "");
    assert!(taken, "{said}");
    assert_eq!(f.run("review=finds-1"), ["a done"]);
    f.merge("a");
    write_operation(&f.repo, &("other", &[], &[], &["other.txt"]));
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "other work"]);
    fs::remove_file(f.notes.join("sessions")).unwrap();
    f
}

const LATER: &str = "plan/operations/a-later-1.toml";

#[test]
fn a_postponed_problem_is_a_task_after_the_merge_and_the_work_that_solves_it_takes_its_date_out() {
    let f = with_postponed("postponed", 20);
    let text = fs::read_to_string(f.repo.join(LATER)).unwrap();
    for part in
        ["a.txt:1: problem 1.", "The names come first.", &format!("due = \"{}\"", in_days(20)), "repairs = \"a\""]
    {
        assert!(text.contains(part), "{part}: {text}");
    }
    // It comes back by itself, after the other new work, because its date is far away.
    assert_eq!(f.run(""), ["a merged", "a-later-1 done", "other done"]);
    assert_eq!(f.workers(), ["other", "a-later-1"]);
    let solved = f.file_of("a-later-1", LATER);
    assert!(
        !solved.contains("due =") && !solved.contains("reason =") && solved.contains("a.txt:1: problem 1."),
        "{solved}"
    );
    f.merge("a-later-1");
    assert!(f.run("").contains(&"a-later-1 merged".to_string()));
}

#[test]
fn a_postponed_problem_goes_first_from_a_week_before_its_date() {
    for (days, first) in [(8, "other"), (7, "a-later-1")] {
        let f = with_postponed(&format!("postponed-{days}"), days);
        f.run("");
        assert_eq!(f.workers()[0], first, "{days} days before");
    }
}

#[test]
fn a_postponed_problem_goes_first_when_its_files_have_too_many() {
    let f = with_postponed("postponed-many", 20);
    replace(&f, "pdd.toml", "max_deferral_days = 30", "max_deferral_days = 30\nmax_open_deferrals_per_area = 0");
    f.run("");
    assert_eq!(f.workers()[0], "a-later-1");
}

#[test]
fn a_postponed_problem_waits_for_the_task_that_the_owner_names() {
    let f = fixture(
        "postponed-after",
        1,
        &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"]), ("gone", &[], &[], &["gone.txt"])],
    );
    pdd_driver::cancel_and_reopen::cancel(&f.repo, &strings(&["gone"])).unwrap();
    f.run("review=finds-1 b=block");
    for (name, why) in
        [("nobody", "the plan has no task 'nobody'"), ("gone", "is cancelled"), ("a", "waits for 'a' anyway")]
    {
        let before = load_record(&f.repo, "a").unwrap();
        let (said, taken) = f.postpone("a", 5, &format!("after = [\"{name}\"]\n"));
        assert!(!taken && said.contains(why), "{name}: {said}");
        assert_eq!(load_record(&f.repo, "a").unwrap(), before);
    }
    assert!(f.postpone("a", 5, "after = [\"b\"]\n").1);
    f.run("review=finds-1 b=block");
    f.merge("a");
    let ends = f.run("review=finds-1 b=block");
    assert!(ends.iter().any(|e| e.starts_with("a-later-1 waits for b:")), "{ends:?}");
}

#[test]
fn a_session_cannot_change_the_task_of_a_postponed_problem() {
    let f = fixture("postponed-rewritten", 1, &[("a", &[], &[], &["a.txt"])]);
    f.run("review=finds-2");
    assert!(f.postpone("a", 20, "").1);
    f.run("review=finds-2");
    let written = f.file_of("a", LATER);
    assert!(written.contains("problem 1."), "{written}");
    // The next session finds the file in its worktree, and writes over it.
    assert!(f.postpone("a", 25, "").1);
    assert_eq!(f.run("review=finds-2 a=rewrites"), ["a done"]);
    assert_eq!(f.file_of("a", LATER), written);
    assert!(f.file_of("a", "plan/operations/a-later-2.toml").contains("problem 2."));
    let out =
        Command::new(env!("CARGO_BIN_EXE_pdd")).args(["pull-request", "a"]).current_dir(&f.repo).output().unwrap();
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let text = fs::read_to_string(json["text"].as_str().unwrap()).unwrap();
    assert!(
        text.contains(&format!("pdd adds the task `a-later-2` for a problem that you postponed until {}", in_days(25))),
        "{text}"
    );
}

#[test]
fn the_page_says_when_a_problem_is_postponed_again_or_its_files_have_too_many() {
    let f = with_postponed("postponed-page", 20);
    replace(&f, "pdd.toml", "max_deferral_days = 30", "max_deferral_days = 30\nmax_open_deferrals_per_area = 1");
    write_operation(&f.repo, &("again", &[], &[], &["a.txt", "again.txt"]));
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "more work"]);
    f.run("review=finds-1 other=block a-later-1=block");
    let page = f.questions("page").2;
    assert!(
        page.contains("These files have 1 open problem that you postponed, and pdd.toml sets the limit 1."),
        "{page}"
    );
    assert!(page.contains("pdd makes it a task with this date") && !page.contains("second time"), "{page}");

    let f = with_postponed("postponed-twice", 3);
    assert!(f.run("review=finds-any").contains(&"a-later-1 blocked".to_string()));
    let page = f.questions("page").2;
    assert!(page.contains("you postpone a second time"), "{page}");
    assert!(f.postpone("a-later-1", 9, "").1);
    f.run("");
    assert!(f.file_of("a-later-1", "plan/operations/a-later-2.toml").contains("repairs = \"a-later-1\""));
}

/// What `pdd ci` says about the change from `base` to HEAD, and whether it passes.
fn ci(f: &Fixture, base: &str) -> (String, bool) {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(["ci", "--base", base]).arg(&f.repo).output().unwrap();
    (String::from_utf8(out.stdout).unwrap(), out.status.success())
}

#[test]
fn ci_refuses_a_change_of_the_files_of_a_late_problem_and_takes_the_one_that_solves_it() {
    let f = with_postponed("postponed-ci", 3);
    replace(&f, LATER, &in_days(3), &in_days(-1));
    let base = commit_of(&f, "HEAD");
    git(&f.repo, &["checkout", "-qb", "change"]);
    fs::write(f.repo.join("a.txt"), "yes, and more\n").unwrap();
    git(&f.repo, &["commit", "-qam", "a change"]);
    let (said, passes) = ci(&f, &base);
    assert!(
        !passes && said.contains("| fail | nothing is late |") && said.contains("a-later-1 is late since"),
        "{said}"
    );
    git(&f.repo, &["checkout", "-q", "-"]);
    f.run("");
    let commit = load_record(&f.repo, "a-later-1").unwrap().unwrap().last_commit.unwrap();
    git(&f.repo, &["checkout", "-q", &commit]);
    let (said, passes) = ci(&f, &base);
    assert!(
        passes
            && said.contains("| pass | nothing is late |")
            && said.contains("solves the postponed problem a-later-1"),
        "{said}"
    );
}

/// Each file of `.pdd/controls/nothing-is-late/`: two versions of a plan, the day, and the changed files.
#[test]
fn every_control_of_the_check_that_nothing_is_late_behaves_as_expected() {
    use pdd_driver::postponed::{nothing_is_late, Tasks};
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.pdd/controls/nothing-is-late");
    let mut seen = (0, 0);
    for case in fs::read_dir(root).unwrap().map(|e| e.unwrap().path()) {
        let wanted: toml::Table = fs::read_to_string(case.join("case.toml")).unwrap().parse().unwrap();
        let text = |key: &str| wanted[key].as_str().unwrap().to_string();
        let changed: Vec<String> =
            wanted["changed"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect();
        let day: jiff::civil::Date = text("today").parse().unwrap();
        let today = day.since(jiff::civil::date(1970, 1, 1)).unwrap().get_days() as u32;
        let owner = pdd_driver::answer::OwnerRules { today: Ok(today), max_deferral_days: Some(30) };
        let late = nothing_is_late(&Tasks::read(&case.join("old")), &Tasks::read(&case.join("new")), &changed, &owner)
            .unwrap();
        let said = [late.problems.clone(), late.notes.clone()].concat().join("\n");
        assert!(late.result == text("expect") && said.contains(&text("says")), "{}: {late:?}", case.display());
        if late.result == "pass" {
            seen.0 += 1
        } else {
            seen.1 += 1
        }
    }
    assert!(seen.0 >= 5 && seen.1 >= 9, "{seen:?}");
}

const STEPS: &str = r#"
title = "A shop"
[[step]]
id = "sell"
title = "People can buy"
after = ["b"]
[[step]]
id = "open-the-shop"
title = "The shop is open"
after = ["sell"]
"#;

/// The boxes of the page that `pdd plan` writes, as "id state".
fn boxes(f: &Fixture, name: &str) -> Vec<String> {
    let directory = f.repo.parent().unwrap().join(format!("{}-{name}", f.repo.file_name().unwrap().to_str().unwrap()));
    let _ = fs::remove_dir_all(&directory);
    let out =
        Command::new(env!("CARGO_BIN_EXE_pdd")).arg("plan").arg(&directory).current_dir(&f.repo).output().unwrap();
    assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let page = fs::read_to_string(directory.join("plan.html")).unwrap();
    let data = page.lines().find_map(|l| l.strip_prefix("const D = ")).unwrap().trim_end_matches(';');
    let json: serde_json::Value = serde_json::from_str(data).unwrap();
    let text = |n: &serde_json::Value, k: &str| n[k].as_str().unwrap().to_string();
    json["nodes"].as_array().unwrap().iter().map(|n| format!("{} {}", text(n, "id"), text(n, "state"))).collect()
}

#[test]
fn the_picture_of_the_plan_shows_what_each_task_does_and_the_steps_after_it() {
    let f = fixture(
        "picture",
        1,
        &[("a", &[], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])],
    );
    fs::write(f.repo.join("plan/steps.toml"), STEPS).unwrap();
    git(&f.repo, &["add", "-Af", "plan/steps.toml"]);
    git(&f.repo, &["commit", "-qm", "the steps"]);
    assert_eq!(boxes(&f, "new"), ["a next", "c next", "b waits", "sell waits", "open-the-shop waits"]);
    f.run("c=block");
    assert_eq!(boxes(&f, "run"), ["a you", "c you", "b waits", "sell waits", "open-the-shop waits"]);
    f.merge("a");
    assert_eq!(boxes(&f, "merged"), ["a done", "c you", "b next", "sell waits", "open-the-shop waits"]);
}

#[test]
fn a_pull_request_shows_only_the_part_of_the_plan_around_its_work() {
    let f = fixture(
        "neighbourhood",
        1,
        &[
            ("a", &[], &[], &["a.txt"]),
            ("b", &["a"], &[], &["b.txt"]),
            ("c", &["b"], &[], &["c.txt"]),
            ("d", &[], &[], &["d.txt"]),
        ],
    );
    f.run("");
    let text = |op: &str| {
        let out =
            Command::new(env!("CARGO_BIN_EXE_pdd")).args(["pull-request", op]).current_dir(&f.repo).output().unwrap();
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        fs::read_to_string(json["text"].as_str().unwrap_or_else(|| panic!("{json}"))).unwrap()
    };
    let a = text("a");
    assert!(a.contains("**This pull request:** A. **After it:** B (waits).\n\n## What changes"), "{a}");
    assert!(a.contains("n0[\"A\"]:::here") && a.contains("n0 --> n1") && !a.contains("\"… C\""), "{a}");
    assert!(!text("d").contains("in the plan"), "work that stands alone has no picture");
    fs::write(f.repo.join("plan/steps.toml"), STEPS.replace("\"b\"", "\"gone\"")).unwrap();
    git(&f.repo, &["add", "-Af", "plan/steps.toml"]);
    git(&f.repo, &["commit", "-qm", "a wrong step"]);
    assert!(text("a").contains("pdd cannot draw the plan: 'sell' comes after 'gone'"), "{}", text("a"));
}

#[test]
fn the_plan_of_this_repository_can_be_drawn() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let config = pdd_driver::config::load(repo).unwrap();
    pdd_driver::plan_picture::picture(repo, &config).unwrap().near(&strings(&["release"])).unwrap();
}

/// A fixture whose project has a planner. `a` gets stuck until the file of another task is there.
fn with_planner(test: &str, sessions: u32, operations: &[Op]) -> Fixture {
    let f = fixture(test, sessions, operations);
    fs::write(f.repo.join(".claude/agents/planner.md"), "You are the planner.\n").unwrap();
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "a planner"]);
    f
}

impl Fixture {
    fn planners(&self) -> usize {
        self.sessions().iter().filter(|l| l.starts_with('+') && l.ends_with(" planner")).count()
    }

    fn pull_request(&self, op: &str) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_pdd"))
            .args(["pull-request", op])
            .current_dir(&self.repo)
            .output()
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        json["text"].as_str().map_or_else(|| json.to_string(), |path| fs::read_to_string(path).unwrap())
    }

    /// The subjects of the commits that `op` adds to the main branch, the oldest first.
    fn commits(&self, op: &str) -> Vec<String> {
        let commit = load_record(&self.repo, op).unwrap().unwrap().last_commit.unwrap();
        let out = Command::new("git")
            .args(["log", "--reverse", "--format=%s", &format!("HEAD..{commit}")])
            .current_dir(&self.repo)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().lines().map(String::from).collect()
    }

    /// The question about the open block of `op`.
    fn why(&self, op: &str) -> String {
        load_record(&self.repo, op).unwrap().unwrap().pending.map(|p| p.why).unwrap_or_default()
    }
}

#[test]
fn a_stuck_task_gets_another_task_before_it_and_comes_back_as_one_change() {
    let f = with_planner("repair", 1, &[("a", &[], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"])]);
    let ends = f.run("a=needs-first plan=add");
    assert!(ends.iter().any(|e| e == "a done") && ends.iter().any(|e| e == "first part of a"), "{ends:?}");
    assert_eq!(f.workers(), ["a", "first", "a"]);
    assert_eq!(f.file_of("a", "first.txt") + &f.file_of("a", "a.txt"), "yes\nyes\n");
    let file = f.file_of("a", "plan/operations/first.toml");
    assert!(file.contains("repairs = \"a\"") && file.contains("position = \"implementer\""), "{file}");
    let commits = f.commits("a");
    assert!(
        commits.len() == 3 && commits[0].contains("first") && commits[1].contains("a"),
        "a commit for each task, and the plan: {commits:?}"
    );
    let text = f.pull_request("a");
    let nobody = text
        .find("let a new task change what no task of yours names:** `first.txt`")
        .unwrap_or_else(|| panic!("{text}"));
    assert!(nobody < text.find("**pdd added a task before `a`**, because it was stuck. New: `first`. The planner says: It needs other").unwrap());
    assert!(f.pull_request("first").contains("its work comes with that one"), "{}", f.pull_request("first"));
    assert!(f.log_types().contains(&"repair".to_string()));
    // The new task counts in the next run too, and after the merge it is in the repository.
    assert!(f.run("a=needs-first").contains(&"first part of a".to_string()));
    f.merge("a");
    assert_eq!(f.run("a=needs-first"), ["a merged", "b done", "first merged"].map(String::from).to_vec());
    assert_eq!((f.planners(), boxes(&f, "end")[0].as_str()), (1, "a done"));
}

#[test]
fn the_parts_of_a_split_build_on_each_other_in_their_order() {
    let f = with_planner("split", 3, &[("a", &[], &[], &["a.txt"])]);
    f.run("a=needs-two two=needs-one plan=split");
    assert_eq!(f.workers(), ["a", "one", "two", "a"]);
    assert_eq!(f.state("a").as_deref(), Some("Done"));
    assert!(f.pull_request("a").contains("**pdd split the task `a`**"));
}

#[test]
fn the_planner_sees_the_reason_and_the_limits_and_no_code() {
    let f = with_planner("planner-sees", 1, &[("a", &[], &[], &["a.txt"])]);
    f.run("a=needs-first plan=add");
    let saw = fs::read_to_string(f.notes.join("planner-saw")).unwrap();
    for part in [
        "# Why a is stuck",
        "At most 4 new tasks",
        "Kinds of a task: code",
        ".pdd/",
        "./plan/operations/a.toml",
        "start.txt",
    ] {
        assert!(saw.contains(part), "{part}: {saw}");
    }
    assert!(!saw.contains("./start.txt"), "it gets the name of the file, and not the file");
}

#[test]
fn what_the_check_refuses_goes_to_the_owner_with_the_reason() {
    for (mode, why) in [
        ("many", "it adds 5 tasks, and the limit is 4"),
        ("two-as-one", "'add-task' adds one task"),
        ("protected", ".pdd/ is protected: only you can decide that"),
        ("above-protected", ".pdd/ is protected"),
        ("taken", "the name 'b' is taken"),
        ("kind", "the kind 'nothing', which has no gate"),
        ("form", "repair.toml: schema:"),
        ("none", "left no repair.toml"),
        ("link", "left no repair.toml"),
        ("question", "it says: With tax?"),
    ] {
        let f =
            with_planner(&format!("refused-{mode}"), 2, &[("a", &[], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"])]);
        let ends = f.run(&format!("a=block plan={mode}"));
        assert_eq!(ends[0], "a blocked", "{mode}");
        assert!(f.why("a").contains(why), "{mode}: {}", f.why("a"));
        assert!(f.questions("page").2.contains("pdd tried to repair the plan"), "{mode}");
        // The next run asks no planner again.
        f.run("a=block plan=add");
        assert_eq!((f.planners(), f.workers().len()), (1, 1), "{mode}");
        assert_eq!(f.state("first"), None);
    }
}

#[test]
fn pdd_repairs_once_and_then_asks_and_an_answer_allows_one_more() {
    let f = with_planner("repair-twice", 1, &[("a", &[], &[], &["a.txt"])]);
    let ends = f.run("a=needs-nothing plan=add");
    assert!(ends.contains(&"a blocked".to_string()), "{ends:?}");
    assert_eq!((f.workers().join(" "), f.planners()), ("a first a".into(), 1));
    f.answer("a");
    let ends = f.run("a=needs-for-a plan=nested");
    assert!(ends.contains(&"a done".to_string()), "{ends:?}");
    assert_eq!((f.workers().join(" "), f.planners()), ("a first a a for-a a".into(), 2));
    assert_eq!(f.file_of("a", "first.txt") + &f.file_of("a", "for-a.txt"), "yes\nyes\n");
    assert_eq!(f.pull_request("a").matches("pdd added a task before").count(), 2);
}

#[test]
fn a_task_that_pdd_added_may_get_one_repair_of_its_own() {
    let f = with_planner("repair-nested", 1, &[("a", &[], &[], &["a.txt"])]);
    let ends = f.run("a=needs-for-a for-a=needs-for-for-a plan=nested");
    assert!(ends.contains(&"a done".to_string()), "{ends:?}");
    assert_eq!(f.workers().join(" "), "a for-a for-for-a for-a a");
    let text = f.pull_request("a");
    assert!(text.contains("before `for-a`") && text.contains("before `a`"), "{text}");
    assert!(!f.file_of("a", "plan/operations/for-for-a.toml").is_empty());
    f.merge("a");
    assert_eq!(f.run(""), ["a merged", "for-a merged", "for-for-a merged"]);
}

#[test]
fn without_a_planner_a_stuck_task_goes_to_the_owner() {
    let f = with_planner("planner-off", 1, &[("a", &[], &[], &["a.txt"])]);
    replace(&f, "pdd.toml", "[pool]", "[plan]\nplanner = false\n[pool]");
    assert_eq!(f.run("a=needs-first plan=add"), ["a blocked"]);
    let g = with_planner("no-repairs", 1, &[("a", &[], &[], &["a.txt"])]);
    fs::write(g.repo.join(".pdd/repairs.toml"), "repair = []\n").unwrap();
    git(&g.repo, &["add", "-A"]);
    git(&g.repo, &["commit", "-qm", "no repairs"]);
    assert_eq!(g.run("a=needs-first plan=add"), ["a blocked"]);
    let h = with_planner("a-finding", 1, &[("a", &[], &[], &["a.txt"])]);
    assert_eq!(h.run("review=finds-any plan=add"), ["a blocked"]);
    assert_eq!(
        (f.planners(), g.planners(), h.planners()),
        (0, 0, 0),
        "off, no repair allowed, and a finding of a reviewer"
    );
}

#[test]
fn a_repair_that_the_file_does_not_allow_is_refused() {
    let f = with_planner("only-split", 1, &[("a", &[], &[], &["a.txt"])]);
    fs::write(f.repo.join(".pdd/repairs.toml"), "[[repair]]\nname = \"split\"\ndoes = \"Smaller tasks.\"\n").unwrap();
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "only split"]);
    assert_eq!(f.run("a=needs-first plan=add"), ["a blocked"]);
    assert!(f.why("a").contains("does not allow the repair 'add-task'"), "{}", f.why("a"));
}

#[test]
fn an_answer_that_comes_before_the_planner_ends_counts() {
    let f = with_planner("answer-first", 2, &[("a", &[], &[], &["a.txt"])]);
    let end = f.run_and_meanwhile("a=ask-once plan=slow", "a", || {
        f.answer("a");
    });
    assert_eq!(end.operations.iter().map(|(n, e)| format!("{n} {}", words(e))).collect::<Vec<_>>(), ["a done"]);
    assert_eq!((f.workers().join(" "), f.state("first")), ("a a".into(), None));
}

#[test]
fn a_cancelled_task_takes_the_tasks_that_pdd_added_for_it_with_it() {
    let f = with_planner("repair-cancel", 1, &[("a", &[], &[], &["a.txt"])]);
    f.run("a=needs-nothing plan=add");
    let said = pdd_driver::cancel_and_reopen::cancel(&f.repo, &strings(&["first"])).unwrap_err();
    assert!(said.contains("cancel or reopen that one"), "{said}");
    let reach = pdd_driver::cancel_and_reopen::cancel(&f.repo, &strings(&["a"])).unwrap();
    assert!(format!("{reach:?}").starts_with("MustName") && format!("{reach:?}").contains("first"), "{reach:?}");
    pdd_driver::cancel_and_reopen::cancel(&f.repo, &strings(&["a", "first"])).unwrap();
    assert_eq!((f.state("a").as_deref(), f.state("first").as_deref()), (Some("Cancelled"), Some("Cancelled")));
    assert_eq!(f.run(""), ["a Cancelled"]);
}

#[test]
fn new_work_before_a_repaired_task_drops_the_tasks_that_stand_on_the_old_work() {
    let f = with_planner("repair-outdated", 1, &[("a", &[], &[], &["a.txt"]), ("p", &[], &[], &["p.txt"])]);
    f.run("a=needs-nothing plan=add");
    f.edit(&[("a", &["p"], &[], &["a.txt"])]);
    f.merge("p");
    f.answer("a");
    let ends = f.run("a=needs-p plan=nested");
    assert!(ends.contains(&"a done".to_string()), "{ends:?}");
    assert_eq!(f.state("first").as_deref(), Some("Cancelled"));
    assert_eq!(f.file_of("a", "first.txt"), "");
}

#[test]
fn two_stuck_tasks_never_share_the_limit_of_sessions_with_more_planners() {
    let f = with_planner("planner-limit", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    let ends = f.run("a=needs-for-a b=needs-for-b plan=nested");
    assert!(ends.contains(&"a done".to_string()) && ends.contains(&"b done".to_string()), "{ends:?}");
    assert_eq!((f.most_at_once(), f.planners()), (1, 2));
}

#[test]
fn the_next_run_goes_on_with_a_repair_after_an_answer() {
    let f = with_planner("repair-next-run", 1, &[("a", &[], &[], &["a.txt"])]);
    f.run("a=needs-nothing first=block plan=add");
    // The repair of `first` is refused, because its name is taken. `a` waits for it.
    assert_eq!((f.state("a"), f.state("first")), (Some("Ready".into()), Some("Blocked".into())));
    f.answer("first");
    let ends = f.run("a=needs-first plan=none");
    assert!(ends.contains(&"a done".to_string()), "{ends:?}");
}

/// `a` asks once. `decisions/tax.md` answers it, and `decisions/old.md` counts no more.
fn with_decisions(test: &str) -> Fixture {
    let f = with_planner(test, 1, &[("a", &[], &[], &["a.txt"])]);
    fs::create_dir_all(f.repo.join("decisions")).unwrap();
    fs::write(
        f.repo.join("decisions/tax.md"),
        "# Tax\n\n| Status | Accepted |\n\nPrices always\ninclude tax. A gift card has none.\n",
    )
    .unwrap();
    fs::write(f.repo.join("decisions/old.md"), "| Status | Superseded |\n\nPrices always include tax.\n").unwrap();
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "decisions"]);
    f
}

#[test]
fn a_question_that_the_owner_decided_before_gets_the_exact_words_as_its_answer() {
    let f = with_decisions("answered");
    assert_eq!(f.run("a=ask-once plan=answer-right"), ["a done"]);
    assert_eq!((f.workers().join(" "), f.planners()), ("a a".into(), 1));
    let record = load_record(&f.repo, "a").unwrap().unwrap();
    let told = record.answer.unwrap();
    assert!(
        told.contains("in decisions/tax.md:\n\n\"Prices always include tax.\"")
            && told.contains("end with need-info again"),
        "{told}"
    );
    let text = f.pull_request("a");
    assert!(text.contains("**pdd answered a question of `a` with your earlier words.** It asked: "), "{text}");
    assert!(text.contains("You wrote in `decisions/tax.md`: \"Prices always include tax.\""), "{text}");
    assert!(text.contains("| **You decide** | Whether your earlier words fit the question"), "{text}");
    assert!(f.log_types().contains(&"answer-from-a-decision".to_string()));
}

#[test]
fn the_reviewer_sees_the_question_and_the_words_that_answered_it() {
    let f = with_decisions("answered-reviewer");
    f.run("a=ask-once plan=answer-right review=keep-brief");
    let brief = fs::read_to_string(f.notes.join("reviewer-brief")).unwrap();
    assert!(
        brief.contains("Prices always include tax.")
            && brief.contains("Report a finding when these words are about another case"),
        "{brief}"
    );
}

#[test]
fn an_answer_that_is_not_in_the_words_of_the_owner_is_refused() {
    for (mode, why) in [
        ("wrong", "the quote is not in decisions/tax.md: \"Prices never include tax.\""),
        ("short", "is too short to show what you decided"),
        ("old", "decisions/old.md, and its status is not Accepted"),
        ("task", "repair.toml: schema:"),
        ("gone", "decisions/gone.md, which is no file with decisions of yours"),
        ("out", "which is no file with decisions of yours"),
    ] {
        let f = with_decisions(&format!("answer-{mode}"));
        assert_eq!(f.run(&format!("a=ask-once plan=answer-{mode}")), ["a blocked"], "{mode}");
        assert!(f.why("a").contains(why), "{mode}: {}", f.why("a"));
        assert!(load_record(&f.repo, "a").unwrap().unwrap().answered.is_empty());
    }
}

#[test]
fn a_task_that_asked_nothing_gets_no_answer_from_a_decision() {
    let f = with_decisions("answer-to-nothing");
    // The gate refuses the work, and no attempt is left.
    assert_eq!(f.run("a=no plan=answer-right"), ["a blocked"]);
    assert!(f.why("a").contains("the task asked no question"), "{}", f.why("a"));
}

#[test]
fn when_the_earlier_words_do_not_help_the_owner_gets_the_question_with_both() {
    let f = with_decisions("answer-does-not-help");
    assert_eq!(f.run("a=block plan=answer-right"), ["a blocked"]);
    assert_eq!((f.workers().join(" "), f.planners()), ("a a".into(), 1));
    let page = f.questions("page").2;
    assert!(
        page.contains("pdd answered an earlier question with your words")
            && page.contains("Prices always include tax."),
        "{page}"
    );
}

#[test]
fn a_stuck_task_waits_for_a_task_that_is_in_the_plan_and_starts_again_after_its_merge() {
    // Both change the same file, so `b` can work only when `a` gives it up.
    let f =
        with_planner("wait", 1, &[("a", &[], &[], &["a.txt", "both.txt"]), ("b", &[], &[], &["b.txt", "both.txt"])]);
    let waits = "a waits for b: it is Done and waits for your merge";
    let ends = f.run("a=needs-b plan=wait-b");
    assert!(ends[0] == "b done" && ends[1].starts_with(waits), "{ends:?}");
    assert!(f.run("a=needs-b")[1].starts_with(waits), "the wait counts in the next run too");
    f.merge("b");
    assert_eq!(f.run("a=needs-b"), ["b merged", "a done"]);
    assert_eq!((f.workers().join(" "), f.planners()), ("a b a".into(), 1));
    assert_eq!(f.commits("a").len(), 1);
    assert!(f.brief("a").contains("so pdd let it wait for other work: b."), "{}", f.brief("a"));
    let text = f.pull_request("a");
    assert!(
        text.contains(
            "**pdd let `a` wait for `b`**, because it was stuck. The planner says: That work is in the plan."
        ),
        "{text}"
    );
    f.merge("a");
    assert_eq!(f.run(""), ["a merged", "b merged"]);
}

#[test]
fn a_wait_that_cannot_help_is_refused() {
    for (target, why) in [
        ("a", "the task cannot wait for itself"),
        ("behind", "'behind' waits for this task, so both would wait for ever"),
        ("merged", "'merged' is finished and merged already"),
        ("before", "the task waits for 'before' already"),
        ("cancelled", "'cancelled' is Cancelled, so the task would wait for ever"),
        ("unknown", "the plan has no task or unit 'unknown'"),
    ] {
        let plan: [Op; 5] = [
            ("a", &["before"], &[], &["a.txt"]),
            ("behind", &["a"], &[], &["behind.txt"]),
            ("before", &[], &[], &["before.txt"]),
            ("merged", &[], &[], &["merged.txt"]),
            ("cancelled", &[], &[], &["cancelled.txt"]),
        ];
        let f = with_planner(&format!("wait-{target}"), 1, &plan);
        f.cancel(&["cancelled"]).unwrap();
        f.run("");
        f.merge("before");
        f.merge("merged");
        let ends = f.run(&format!("a=block plan=wait-{target}"));
        assert!(f.why("a").contains(why), "{target}: {ends:?} {}", f.why("a"));
    }
}

#[test]
fn a_task_on_work_that_pdd_added_gets_no_wait() {
    let f = with_planner("wait-part", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    f.run("a=needs-first first=needs-b plan=first-then-wait-b");
    assert!(f.why("first").contains("this task stands on work that pdd added"), "{}", f.why("first"));
}

#[test]
fn a_wait_ends_when_the_owner_takes_the_other_task_out_or_puts_it_behind() {
    let plan: [Op; 2] = [("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])];
    let stuck = |test: &str| {
        let f = with_planner(test, 1, &plan);
        let ends = f.run("a=needs-b b=block plan=wait-b");
        assert!(ends[1].starts_with("a waits for b"), "{ends:?}");
        f
    };
    // The owner never said that `a` needs `b`, so a cancel of `b` leaves `a` in the plan.
    let f = stuck("wait-cancelled");
    assert!(matches!(f.cancel(&["b"]).unwrap(), Change::Made(_)));
    assert_eq!(f.state("a").as_deref(), Some("Ready"));
    assert!(f.run("a=pass").contains(&"a done".to_string()));

    let f = stuck("wait-turned");
    f.edit(&[("a", &[], &[], &["a.txt"]), ("b", &["a"], &[], &["b.txt"])]);
    assert!(f.run("a=pass").contains(&"a done".to_string()));
}

#[test]
fn a_task_that_is_stuck_again_after_its_wait_goes_to_the_owner() {
    let f = with_planner("wait-once", 1, &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"])]);
    f.run("a=block plan=wait-b");
    f.merge("b");
    assert_eq!(f.run("a=block plan=add"), ["b merged", "a blocked"]);
    assert_eq!(f.planners(), 1);
}

#[test]
fn the_planner_sees_how_far_the_other_work_is() {
    let f = with_planner(
        "planner-sees-plan",
        1,
        &[("a", &[], &[], &["a.txt"]), ("b", &[], &[], &["b.txt"]), ("c", &[], &[], &["c.txt"])],
    );
    f.run("a=pass b=pass c=no plan=none");
    f.merge("b");
    f.answer("c");
    f.run("c=block plan=none");
    let saw = fs::read_to_string(f.notes.join("planner-saw")).unwrap();
    for part in ["- the task `a` is Done and waits for your merge", "- the task `b` is finished and merged"] {
        assert!(saw.contains(part), "{part}: {saw}");
    }
}
