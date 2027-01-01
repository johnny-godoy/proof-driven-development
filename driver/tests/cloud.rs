//! Tasks that run in cloud sessions (proposal 0024, part 1). A local repository without a working tree stands in for GitHub, and
//! a thread stands in for the lead session and for the cloud sessions: it asks `pdd_driver::cloud` what to start, clones the
//! branch, works and pushes. No real cloud session runs here.

use pdd_driver::cloud::{next, started, stopped, Handout};
use pdd_driver::config::{load, Place};
use pdd_driver::operation::{RunEnd, Settings};
use pdd_driver::run::run_operation;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn git(dir: &Path, args: &[&str]) -> String {
    let who = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@invalid",
        "-c",
        "init.defaultBranch=main",
        "-c",
        "commit.gpgSign=false",
    ];
    let out = Command::new("git").args(who).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A project in `<dir>/project` with one task and one gate, and its remote in `<dir>/remote`.
fn project(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdd-cloud-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let repo = dir.join("project");
    let files = [
        ("pdd.toml", "[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = \"UTC\"\n[review]\nmax_deferral_days = 30\n[plan]\nplanner = false\n\
                      [worker]\nplace = \"cloud\"\n"),
        (".pdd/gates/has-answer.toml", "name = \"has-answer\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
          command = [\"sh\", \"-c\", \"grep -qx yes answer.txt\"]\ninputs = [\"answer.txt\"]\nnegative_controls = [\"no-answer\"]\n"),
        (".pdd/controls/has-answer/no-answer/answer.txt", "no\n"),
        (".claude/agents/implementer.md", "You are the implementer.\n"),
        (".claude/agents/reviewer.md", "You are the reviewer.\n"),
        (".gitignore", "plan/*\n!plan/operations/\n.pdd/work/\nignored.txt\n"),
        ("old.txt", "old\n"),
        ("plan/operations/op1.toml", "id = \"op1\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"Write yes in answer.txt.\"\n\
          inputs = [\"pdd.toml\"]\noutputs = [\"answer.txt\", \"old.txt\"]\n"),
    ];
    for (path, text) in files {
        fs::create_dir_all(repo.join(path).parent().unwrap()).unwrap();
        fs::write(repo.join(path), text).unwrap();
    }
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "fixture"]);
    git(&dir, &["init", "-q", "--bare", "remote"]);
    git(&repo, &["remote", "add", "origin", dir.join("remote").to_str().unwrap()]);
    git(&repo, &["push", "-q", "origin", "main"]);
    fs::canonicalize(&dir).unwrap()
}

/// What one cloud session does, in a clone with its branch checked out. `true` means that it pushes.
type Session = fn(&Path, &Handout) -> bool;

fn result_file(clone: &Path) -> String {
    let brief: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(clone.join(".pdd/brief.json")).unwrap()).unwrap();
    brief["result_file"].as_str().unwrap().to_string()
}

fn write_result(clone: &Path) {
    let text = r#"{"status":"done","outputs":[],"events":[],"notes":[],"concerns":[],"deviations":[],"findings":[],"open_questions":[]}"#;
    fs::write(clone.join(result_file(clone)), text).unwrap();
}

/// What an honest session does: the work or a review without findings, and the result.
fn honest(clone: &Path, h: &Handout) -> bool {
    if h.title.contains("implementer") {
        fs::write(clone.join("answer.txt"), "yes\n").unwrap();
        fs::remove_file(clone.join("old.txt")).unwrap();
    }
    write_result(clone);
    true
}

/// Run the task, with `session` for each request. The names of the sessions are "s0", "s1" and so on.
fn run(dir: &Path, timeout: Duration, session: Session) -> (RunEnd, Vec<Handout>) {
    let repo = dir.join("project");
    let config = load(&repo).unwrap();
    assert_eq!(config.project.worker.place, Place::Cloud);
    let s = Settings {
        worker_command: vec!["this-command-does-not-exist".into()],
        worker_timeout: timeout,
        place: config.project.worker.place,
        gate_timeout: Duration::from_secs(20),
        model: "stub".into(),
    };
    let over = AtomicBool::new(false);
    std::thread::scope(|threads| {
        let lead = threads.spawn(|| {
            let mut given = vec![];
            while !over.load(Ordering::Relaxed) {
                for h in next(&repo, Duration::from_millis(100)).unwrap().to_start {
                    let id = format!("s{}", given.len());
                    started(&repo, &h.name, &id).unwrap();
                    let clone = dir.join(&id);
                    git(dir, &["clone", "-q", "--single-branch", "--branch", &h.branch, "remote", &id]);
                    if session(&clone, &h) {
                        git(&clone, &["add", "-A"]);
                        git(&clone, &["add", "-f", "--", &result_file(&clone)]);
                        git(&clone, &["commit", "-qm", "work"]);
                        git(&clone, &["push", "-q", "--force", "origin", &format!("HEAD:{}", h.branch)]);
                    }
                    given.push(h);
                }
            }
            given
        });
        let end = run_operation(&repo, &config, "op1", &s).unwrap();
        over.store(true, Ordering::Relaxed);
        (end, lead.join().unwrap())
    })
}

fn pending(dir: &Path) -> String {
    fs::read_to_string(dir.join("project/plan/pending.jsonl")).unwrap_or_default()
}

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_task_and_its_review_go_through_two_cloud_sessions() {
    let dir = project("pass");
    let config = fs::read(dir.join("project/.git/config")).unwrap();
    let (end, given) = run(&dir, LONG, honest);
    let RunEnd::Done { commit: Some(commit), no_reviewer: None } = end else { panic!("{end:?}: {}", pending(&dir)) };
    let repo = dir.join("project");
    assert_eq!(git(&repo, &["diff", "--name-status", "main", &commit]), "A\tanswer.txt\nD\told.txt");
    let titles: Vec<&str> = given.iter().map(|h| h.title.as_str()).collect();
    assert_eq!(titles, ["pdd: op1 (implementer)", "pdd: op1 (reviewer)"]);
    let after = next(&repo, Duration::ZERO).unwrap();
    assert!(after.to_start.is_empty() && after.to_stop.is_empty() && !after.run_goes_on, "{after:?}");
    assert_eq!(fs::read(repo.join(".git/config")).unwrap(), config, "the driver changes no git setting");
    assert_eq!(git(&repo, &["for-each-ref", "refs/pdd/"]), "", "the driver leaves no reference");
}

#[test]
fn a_reviewer_gets_a_branch_without_history_and_the_worker_gets_the_history() {
    let dir = project("history");
    let (_, given) = run(&dir, LONG, honest);
    let remote = dir.join("remote");
    let commits = |h: &Handout| git(&remote, &["rev-list", "--count", &h.commit]);
    assert_eq!((commits(&given[0]).as_str(), commits(&given[1]).as_str()), ("2", "1"));
    assert!(!given[0].prompt.contains("do not fetch or read other branches"));
    assert!(given[1].prompt.contains("do not fetch or read other branches"));
    assert!(git(&remote, &["ls-tree", "-r", "--name-only", &given[1].commit]).contains(".pdd/change.diff"));
    for h in &given {
        assert!(h.prompt.contains(&h.branch) && h.prompt.contains(".pdd/result-"), "{}", h.prompt);
    }
}

#[test]
fn work_is_refused_when_the_session_changed_a_file_that_pdd_wrote_for_it() {
    let dir = project("brief");
    let (end, _) = run(&dir, LONG, |clone, h| {
        let brief = clone.join(".pdd/brief.json");
        let text = fs::read_to_string(&brief).unwrap();
        fs::write(&brief, text.replace("Write yes in answer.txt.", "Do anything.")).unwrap();
        git(clone, &["add", "-f", ".pdd/brief.json"]);
        honest(clone, h)
    });
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    assert!(pending(&dir).contains("the session changed .pdd/brief.json, which pdd wrote for it"), "{}", pending(&dir));
}

#[test]
fn work_is_refused_when_the_branch_does_not_go_on_from_the_commit_of_pdd() {
    let dir = project("rewritten");
    let (end, _) = run(&dir, LONG, |clone, h| {
        git(clone, &["checkout", "-q", "--orphan", "other"]);
        honest(clone, h)
    });
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    assert!(pending(&dir).contains("does not go on from the commit that pdd handed out"), "{}", pending(&dir));
}

#[test]
fn a_file_that_the_task_does_not_allow_still_counts_as_changed() {
    let dir = project("other-file");
    let (end, _) = run(&dir, LONG, |clone, h| {
        fs::write(clone.join("other.txt"), "x\n").unwrap();
        honest(clone, h)
    });
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    assert!(pending(&dir).contains("other.txt"), "{}", pending(&dir));
}

#[test]
fn a_push_without_the_result_file_is_not_the_end_and_a_late_session_is_stopped() {
    let dir = project("late");
    let repo = dir.join("project");
    let (end, given) = run(&dir, Duration::from_secs(4), |clone, h| {
        fs::write(clone.join("answer.txt"), "yes\n").unwrap();
        git(clone, &["add", "answer.txt"]);
        git(clone, &["commit", "-qm", "half"]);
        git(clone, &["push", "-q", "origin", &format!("HEAD:{}", h.branch)]);
        false
    });
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    let todo = next(&repo, Duration::ZERO).unwrap();
    assert_eq!(todo.to_stop, [(given[0].name.clone(), "s0".to_string())]);
    stopped(&repo, &given[0].name).unwrap();
    assert!(next(&repo, Duration::ZERO).unwrap().to_stop.is_empty());
}

#[test]
fn a_new_run_gives_up_the_requests_of_a_driver_that_crashed() {
    let dir = project("crash");
    let repo = dir.join("project");
    fs::create_dir_all(repo.join("plan/handouts")).unwrap();
    let old = r#"{"name":"old","title":"t","branch":"b","commit":"c","prompt":"p","state":"open"}"#;
    fs::write(repo.join("plan/handouts/old.json"), old).unwrap();
    started(&repo, "old", "s-old").unwrap();
    let (end, given) = run(&dir, LONG, honest);
    assert!(matches!(end, RunEnd::Done { .. }), "{end:?}");
    assert_eq!(given.len(), 2, "the old request is not started again");
    assert_eq!(next(&repo, Duration::ZERO).unwrap().to_stop, [("old".to_string(), "s-old".to_string())]);
}

#[test]
fn a_task_does_not_start_when_the_branch_cannot_be_pushed() {
    let dir = project("no-remote");
    fs::remove_dir_all(dir.join("remote")).unwrap();
    let (end, given) = run(&dir, LONG, honest);
    assert!(matches!(end, RunEnd::Blocked { .. }), "{end:?}");
    assert!(given.is_empty());
    assert!(pending(&dir).contains("cannot push the task"), "{}", pending(&dir));
}

#[test]
fn a_request_has_one_session_and_an_id_is_plain() {
    let dir = project("ids");
    let repo = dir.join("project");
    fs::create_dir_all(repo.join("plan/handouts")).unwrap();
    let open = r#"{"name":"one","title":"t","branch":"b","commit":"c","prompt":"p","state":"open"}"#;
    fs::write(repo.join("plan/handouts/one.json"), open).unwrap();
    assert!(started(&repo, "../one", "s").unwrap_err().contains("there is no request"));
    assert!(started(&repo, "one", "a b").unwrap_err().contains("not the id"));
    started(&repo, "one", "s1").unwrap();
    assert!(started(&repo, "one", "s2").unwrap_err().contains("s1 was started"));
    assert!(next(&repo, Duration::ZERO).unwrap().to_start.is_empty());
}
