//! The loop of a unit with a stand-in for `claude` (proposal 0014, part 4). The duties T1 to T10 are in the spec of the unit
//! `unit_loop`. The gates are small scripts here (fixtures/unit/gate.sh); `scripts/test_loop.py` tests the real ones.

use pdd_driver::config::{load, Place};
use pdd_driver::operation::{load_record, RunEnd, Settings};
use pdd_driver::receipts::{append_record, read_log, verify_log};
use pdd_driver::run::{run_plan, PlanEnd, UnitEnd};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const POSITIONS: [&str; 6] = ["spec-writer", "statement-writer", "red-team", "kill-writer", "implementer", "reviewer"];
const KILLED: &str = "by";

fn git(dir: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"];
    let out = Command::new("git").args(who).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn write(dir: &Path, path: &str, text: &str) {
    fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
    fs::write(dir.join(path), text).unwrap();
}

struct Fixture {
    root: PathBuf,
    repo: PathBuf,
    notes: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Fixture {
    /// A repository with one unit. `sessions` says what the stand-in does in each position.
    fn new(test: &str, sessions: Value) -> Fixture {
        let root = std::env::temp_dir().join(format!("pdd-units-{}-{test}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let f = Fixture { repo: root.join("repo"), notes: root.join("notes"), root };
        fs::create_dir_all(&f.notes).unwrap();
        f.sessions_do(sessions);
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unit");
        write(
            &f.repo,
            "pdd.toml",
            &format!(
                "[budgets.retries]\nunit-code = 1\n[humans.owner]\ntime_zone = \"UTC\"\n[loop]\nattack_rounds = 3\n\
             [worker]\ncommand = [\"python3\", \"{}\", \"{}\"]\n",
                fixtures.join("stand_in.py").display(),
                f.notes.display(),
            ),
        );
        for step in ["spec", "statements", "attack", "kill", "code"] {
            write(
                &f.repo,
                &format!(".pdd/gates/unit-{step}.toml"),
                &format!(
                "name = \"unit-{step}\"\nkinds = [\"unit-{step}\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
                 command = [\"sh\", \"{{base}}/gate.sh\", \"{step}\"]\ninputs = []\nnegative_controls = [\"refused\"]\n"
            ),
            );
            write(&f.repo, &format!(".pdd/controls/unit-{step}/refused/IS_CONTROL"), "x\n");
        }
        fs::copy(fixtures.join("gate.sh"), f.repo.join("gate.sh")).unwrap();
        for p in POSITIONS {
            write(&f.repo, &format!(".claude/agents/{p}.md"), &format!("You are the {p}.\n"));
        }
        write(&f.repo, ".gitignore", "plan/*\n!plan/operations/\n!plan/units/\n.pdd/work/\n");
        write(&f.repo, "core/src/lib.rs", "pub mod holders;\n");
        write(&f.repo, "requirements.md", "One holder.\n");
        write(&f.repo, "plan/units/holders.toml", &unit_file("holders", &[]));
        git(&f.repo, &["init", "-q"]);
        git(&f.repo, &["add", "-A"]);
        git(&f.repo, &["commit", "-qm", "fixture"]);
        f
    }

    fn sessions_do(&self, sessions: Value) {
        fs::write(self.notes.join("do.json"), sessions.to_string()).unwrap();
    }

    fn run_all(&self) -> PlanEnd {
        let config = load(&self.repo).unwrap();
        let s = Settings {
            worker_command: config.project.worker.command.clone(),
            worker_timeout: Duration::from_secs(20),
            place: Place::Here,
            gate_timeout: Duration::from_secs(20),
            model: "stand-in".into(),
        };
        let end = run_plan(&self.repo, &config, &s).unwrap();
        assert!(verify_log(&self.repo.join("plan/events.jsonl")).unwrap());
        end
    }

    fn run(&self) -> UnitEnd {
        self.run_all().units.remove(0).1
    }

    fn log(&self) -> Vec<Value> {
        let log = read_log(&self.repo.join("plan/events.jsonl")).unwrap();
        log.entries.iter().map(|e| serde_json::from_slice(&e.content).unwrap()).collect()
    }

    fn states(&self) -> Vec<Value> {
        self.log().into_iter().filter(|e| e["type"] == "unit").map(|mut e| e["state"].take()).collect()
    }

    /// Every step that started, in the order in which they did.
    fn steps(&self) -> Vec<String> {
        let started = |e: &Value| e["event"] == "SlotAssigned" && e["outcome"] == "stepped";
        let name = |e: Value| e["operation"].as_str().unwrap().strip_prefix("holders.").unwrap().to_string();
        self.log().into_iter().filter(started).map(name).collect()
    }

    /// What session `count` of a step was told and found.
    fn session(&self, step: &str, count: u32) -> Value {
        let path = self.notes.join(format!("holders.{step}.{count}.json"));
        serde_json::from_slice(&fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
    }

    fn task(&self, step: &str) -> String {
        self.session(step, 1)["brief"]["task"].as_str().unwrap().to_string()
    }

    /// The files of the unit branch.
    fn branch(&self) -> Vec<String> {
        git(&self.repo, &["ls-tree", "-r", "--name-only", "pdd/unit/holders"]).lines().map(str::to_string).collect()
    }

    fn pdd(&self, args: &[&str]) -> (Option<i32>, Value) {
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(args).current_dir(&self.repo).output().unwrap();
        let json = serde_json::from_slice(&out.stdout);
        (out.status.code(), json.unwrap_or_else(|_| panic!("{args:?}: {}", String::from_utf8_lossy(&out.stderr))))
    }

    fn decide(&self, args: &[&str]) {
        let (code, json) = self.pdd(&[&["decide", "holders", "--text"], args].concat());
        assert_eq!(code, Some(0), "{json}");
    }

    /// `pdd questions`: what it prints, and the page file.
    fn questions(&self, name: &str) -> (Value, String) {
        let dir = self.root.join(name);
        let (code, json) = self.pdd(&["questions", dir.to_str().unwrap()]);
        assert_eq!(code, Some(0), "{json}");
        let page = fs::read_to_string(dir.join("questions.toml")).unwrap_or_default();
        assert_eq!(dir.join("questions.html").exists(), !page.is_empty());
        (json, page)
    }

    /// `pdd questions --take`, with the line that the page writes for pdd.
    fn take(&self, answers: Value) -> (Option<i32>, Value) {
        let file = self.notes.join("copied.txt");
        fs::write(&file, format!("Answers to What pdd needs\n\n{}\n", json!({ "pdd_answers": answers }))).unwrap();
        self.pdd(&["questions", "--take", file.to_str().unwrap()])
    }

    fn merge(&self, branch: &str) {
        git(&self.repo, &["merge", "-q", "--no-ff", "-m", "merge", branch]);
    }

    fn commit(&self, path: &str, text: &str) {
        write(&self.repo, path, text);
        git(&self.repo, &["add", "-A"]);
        git(&self.repo, &["commit", "-qm", path]);
    }

    /// One session at a time, and one more operation that is no step of the unit.
    fn with_one_session_and_the_operation(&self, name: &str) {
        let config = fs::read_to_string(self.repo.join("pdd.toml")).unwrap();
        self.commit("pdd.toml", &(config + "[pool]\nsessions = 1\n"));
        write(&self.repo, ".pdd/controls/written/is-not/IS_CONTROL", "x\n");
        self.commit(
            ".pdd/gates/written.toml",
            &format!(
                "name = \"written\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
             command = [\"test\", \"-f\", \"{name}.txt\"]\ninputs = []\nnegative_controls = [\"is-not\"]\n"
            ),
        );
        self.commit(
            &format!("plan/operations/{name}.toml"),
            &format!(
                "id = \"{name}\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"Write it.\"\ninputs = []\n\
             outputs = [\"{name}.txt\"]\nafter = []\n"
            ),
        );
    }

    /// Everything that started, in the order in which it did.
    fn started(&self) -> Vec<String> {
        let started = |e: &Value| e["event"] == "SlotAssigned" && e["outcome"] == "stepped";
        self.log().iter().filter(|e| started(e)).map(|e| e["operation"].as_str().unwrap().to_string()).collect()
    }

    fn statement_in(&self, revision: &str) -> String {
        git(&self.repo, &["show", &format!("{revision}:statements/holders/one.rs")])
    }

    /// A unit whose statements the owner approved and merged.
    fn approved(test: &str, sessions: Value) -> Fixture {
        let f = Fixture::new(test, sessions);
        waits_for_approval(f.run());
        f.decide(&["1", "approve"]);
        f.merge("pdd/statements/holders");
        f
    }

    fn answer(&self, step: &str, more: &str) {
        let step = format!("holders.{step}");
        let block = load_record(&self.repo, &step).unwrap().unwrap().phase;
        let file = self.notes.join("answer.toml");
        fs::write(&file, format!("operation = \"{step}\"\nblock = {block}\ntext = \"Go on.\"\n{more}")).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("answer").args([&file, &self.repo]).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }
}

fn unit_file(id: &str, after: &[&str]) -> String {
    format!(
        "id = \"{id}\"\npurpose = \"Who holds a file.\"\nrequirements = [\"requirements.md\"]\n\
         directory = \"core/src/{id}\"\nfunctions = [\"holder\"]\nafter = {after:?}\n"
    )
}

fn waits_for_approval(end: UnitEnd) {
    assert!(matches!(&end, UnitEnd::WaitForApproval { not_reviewed, .. } if not_reviewed.is_empty()), "{end:?}");
}

fn blocked_at(end: UnitEnd, name: &str) {
    assert!(matches!(&end, UnitEnd::Blocked { step, .. } if *step == format!("holders.{name}")), "{end:?}");
}

/// The whole table "The steps of a unit", up to the approval: a survivor, a kill, and a round with none.
#[test]
fn a_unit_runs_from_its_file_to_the_approval() {
    let f = Fixture::new("whole", json!({ "red-team": ["gap", KILLED], "reviewer": [[]] }));
    let head = git(&f.repo, &["rev-parse", "HEAD"]);
    waits_for_approval(f.run());
    assert_eq!(
        f.steps(),
        ["1-spec", "2-statements", "3-attack", "4-kill", "5-attack", "6-statement-review", "7-code", "8-code-review",]
    );
    assert!(f.task("4-kill").contains("survivor: gap"));
    let last = f.states().pop().unwrap();
    // T1: the statements and the kill each handed in a new text.
    assert_eq!(
        last["loop"],
        json!({
            "stage": "BranchCheck", "text": 2, "approved": false, "rounds_left": 1, "send_backs_left": 2
        })
    );
    assert_eq!(git(&f.repo, &["rev-parse", "pdd/unit/holders"]), last["commit"]);
    assert_eq!(git(&f.repo, &["rev-parse", "HEAD"]), head, "the driver does not merge");
    let files = f.branch();
    for file in ["core/src/holders/decide.rs", "core/src/holders/spec.rs", "statements/holders/one.rs"] {
        assert!(files.contains(&file.to_string()), "{file}: {files:?}");
    }
    assert_eq!(files.iter().filter(|p| p.starts_with("mutants/")).count(), 2);
    assert_eq!(f.session("1-spec", 1)["unit"], "holders");
}

#[test]
fn no_session_finds_what_its_position_must_not_see() {
    let f = Fixture::new("hidden", json!({ "red-team": ["gap", KILLED], "reviewer": [[], ["code: x"], []] }));
    waits_for_approval(f.run());
    let hidden = [
        ("1-spec", vec!["statements/", "mutants/", "decide.rs"]),
        ("2-statements", vec!["mutants/", "decide.rs"]),
        ("5-attack", vec!["decide.rs"]),
        ("4-kill", vec!["decide.rs"]),
        ("6-statement-review", vec!["mutants/"]),
        ("7-code", vec!["mutants/"]),
        ("8-code-review", vec!["mutants/"]),
    ];
    for (step, names) in hidden {
        let session = f.session(step, 1);
        let all = format!("{}{}", session["found"], session["change"]);
        names.iter().for_each(|n| assert!(!all.contains(n), "{step} finds {n}: {all}"));
    }
    let change = f.session("8-code-review", 1)["change"].to_string();
    assert!(change.contains("code holders.7-code"), "{change}");
}

/// T2: the round counts only with every earlier mutant. The second red team writes a mutant that is killed, and the first
/// one survives again because the kill writer did not kill it: its own gate refuses that.
#[test]
fn a_kill_that_leaves_a_survivor_does_not_pass() {
    let f = Fixture::new("kill", json!({ "red-team": ["gap"], "kill-writer": ["ask"], "reviewer": [[]] }));
    blocked_at(f.run(), "4-kill");
    f.sessions_do(json!({ "red-team": ["crash"] }));
    // With no survivor named in its task a session could not know the word.
    f.answer("4-kill", "");
    blocked_at(f.run(), "5-attack");
    let record = load_record(&f.repo, "holders.5-attack").unwrap().unwrap();
    assert!(record.failure_log.unwrap().contains("unit-kill: unknown"), "a broken judge is no survivor");
}

#[test]
fn the_driver_asks_after_the_last_round() {
    let f = Fixture::new("rounds", json!({ "red-team": ["one", "two", "three", "four"], "reviewer": [[]] }));
    let end = f.run();
    assert!(
        matches!(&end, UnitEnd::AskAfterLastRound { text: 3, survivors } if survivors.contains("three")),
        "{end:?}"
    );
    assert_eq!(f.steps().iter().filter(|s| s.ends_with("attack")).count(), 3);
    assert!(!f.steps().iter().any(|s| s.contains("code")), "R1: no code before a round without a survivor");
}

#[test]
fn a_finding_sends_the_unit_back_to_the_writer_that_it_names() {
    let f = Fixture::new(
        "back",
        json!({
            "red-team": [KILLED], "reviewer": [[], ["code: slow", "statements: a gap"], [], ["code: wrong"], []]
        }),
    );
    waits_for_approval(f.run());
    assert_eq!(
        f.steps(),
        [
            "1-spec",
            "2-statements",
            "3-attack",
            "4-statement-review",
            "5-code",
            "6-code-review",
            "7-statements",
            "8-attack",
            "9-statement-review",
            "10-code",
            "11-code-review",
            "12-code",
            "13-code-review",
        ]
    );
    // T5: the reasons reach the session, and only that one.
    assert!(f.task("7-statements").contains("statements: a gap") && !f.task("8-attack").contains("a gap"));
    assert!(f.task("12-code").contains("code: wrong"));
    // T6: no writer of statements finds code. After `code:` the implementer finds its own.
    assert!(!f.session("7-statements", 1)["found"].to_string().contains("decide.rs"));
    assert!(!f.session("10-code", 1)["found"].to_string().contains("decide.rs"));
    assert!(f.session("12-code", 1)["found"].to_string().contains("decide.rs"));
}

/// T4: at most two times, and never on a finding that does not say what must change.
#[test]
fn a_finding_that_an_agent_may_not_act_on_is_a_question_for_the_owner() {
    let f = Fixture::new(
        "asks",
        json!({ "red-team": [KILLED], "reviewer": [["statements: a"], ["spec: b"], ["statements: c"]] }),
    );
    blocked_at(f.run(), "11-statement-review");
    let more = "findings = [{ number = 1, decision = \"accepted\" }]\n";
    f.sessions_do(json!({ "red-team": [KILLED], "reviewer": [["it is odd"], []] }));
    f.answer("11-statement-review", more);
    // The owner's yes sends it back, and the rounds and the send-backs start again.
    blocked_at(f.run(), "14-statement-review");
    assert!(f.task("12-statements").contains("statements: c"));
    let last = f.states().pop().unwrap()["loop"].take();
    assert_eq!((&last["rounds_left"], &last["send_backs_left"]), (&json!(2), &json!(2)));
    // The owner's no lets the review go on.
    f.answer(
        "14-statement-review",
        "findings = [{ number = 1, decision = \"rejected\", clause = \"the unit file\" }]\n",
    );
    waits_for_approval(f.run());
}

#[test]
fn a_failed_gate_gives_the_session_its_work_back_and_the_log() {
    let f = Fixture::new("retry", json!({ "red-team": [KILLED], "implementer": ["bad", "work"], "reviewer": [[]] }));
    waits_for_approval(f.run());
    let retry = f.session("5-code", 2);
    assert!(retry["brief"]["failure_log"].as_str().unwrap().contains("unit-code: fail"));
    assert!(retry["found"].to_string().contains("decide.rs"));
}

#[test]
fn a_second_try_can_add_only_how_the_code_is_shown() {
    let f = Fixture::new("shown", json!({ "red-team": [KILLED], "implementer": ["work", "show"], "reviewer": [[]] }));
    write(&f.repo, "wants-shown", "x");
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "ask how a change is shown"]);
    waits_for_approval(f.run());
    assert!(f.session("5-code", 2)["brief"]["failure_log"].as_str().unwrap().contains("unit-code: fail"));
    let lines = git(&f.repo, &["log", "--format=%(trailers:key=Shown-By,valueonly)", "main..pdd/unit/holders"]);
    assert_eq!(lines.trim(), "nothing to see, no person calls it yet");
}

#[test]
fn work_outside_the_position_does_not_count() {
    let f = Fixture::new("forbidden", json!({ "statement-writer": ["forbidden"] }));
    blocked_at(f.run(), "2-statements");
    let record = load_record(&f.repo, "holders.2-statements").unwrap().unwrap();
    assert!(record.failure_log.unwrap().contains("mutants/holders/mine.rs: the statement-writer may not change it"));
    assert!(!f.branch().iter().any(|p| p.starts_with("mutants/")));
}

/// After a crash the log is right: the branch follows it, and a branch with other work stops the unit.
#[test]
fn a_later_run_goes_on_from_the_log() {
    let f = Fixture::new("crash", json!({ "statement-writer": ["ask"], "red-team": [KILLED], "reviewer": [[]] }));
    blocked_at(f.run(), "2-statements");
    let at = git(&f.repo, &["rev-parse", "pdd/unit/holders"]);
    git(&f.repo, &["update-ref", "refs/heads/pdd/unit/holders", "HEAD"]);
    // A commit on the base branch does not move the ground under the unit.
    write(&f.repo, "requirements.md", "Two holders.\n");
    git(&f.repo, &["commit", "-qam", "later"]);
    f.sessions_do(json!({ "red-team": [KILLED], "reviewer": [[]] }));
    f.answer("2-statements", "");
    let end = f.run();
    waits_for_approval(end);
    let start = f.states()[0]["start"].as_str().unwrap().to_string();
    assert!(f.states().iter().all(|s| s["start"] == start.as_str()));
    assert_eq!(git(&f.repo, &["show", "pdd/unit/holders:requirements.md"]), "One holder.");
    git(&f.repo, &["merge-base", "--is-ancestor", &at, "pdd/unit/holders"]);

    git(&f.repo, &["branch", "-f", "pdd/unit/holders", "HEAD"]);
    let end = f.run();
    assert!(matches!(&end, UnitEnd::Stopped(why) if why.contains("work that is not of pdd")), "{end:?}");
}

/// The method is an index and a file for each topic. The writer gets the last commit that changed one of them.
#[test]
fn the_statement_writer_gets_the_commit_of_the_last_change_of_the_method() {
    let f = Fixture::new("method", json!({ "statement-writer": ["ask"] }));
    let commit = |path: &str| {
        write(&f.repo, path, "x\n");
        git(&f.repo, &["add", "-A"]);
        git(&f.repo, &["commit", "-qm", path]);
        git(&f.repo, &["rev-parse", "HEAD"])
    };
    commit("docs/method.md");
    let method = commit("docs/method/loop.md");
    commit("other.md");
    f.run();
    assert!(f.task("2-statements").contains(&format!("The commit for `pdd-method-commit` is {method}.")));
}

/// T9 and T10: a state that the core did not give stops the unit, or the log.
#[test]
fn a_changed_unit_file_or_log_stops_the_unit() {
    let f = Fixture::new("changed", json!({ "statement-writer": ["ask"] }));
    f.run();
    let text = unit_file("holders", &[]).replace("Who holds", "What holds");
    write(&f.repo, "plan/units/holders.toml", &text);
    git(&f.repo, &["commit", "-qam", "edit"]);
    let end = f.run();
    assert!(matches!(&end, UnitEnd::Stopped(why) if why.contains("put the old text back")), "{end:?}");

    let log = f.repo.join("plan/events.jsonl");
    append_record(&log, &json!({ "type": "unit", "unit": "holders", "state": { "loop": "Done" } })).unwrap();
    let config = load(&f.repo).unwrap();
    let s = Settings {
        worker_command: vec![],
        worker_timeout: Duration::ZERO,
        place: Place::Here,
        gate_timeout: Duration::ZERO,
        model: "x".into(),
    };
    assert!(run_plan(&f.repo, &config, &s).unwrap_err().contains("the log, unit 'holders'"));
}

#[test]
fn a_mistake_in_the_files_of_the_interview_stops_the_run_before_any_session() {
    let f = Fixture::new("interview", json!({ "red-team": [KILLED], "reviewer": [[]], "implementer": ["work"] }));
    let commit = || {
        git(&f.repo, &["add", "-A"]);
        git(&f.repo, &["commit", "-qm", "interview"]);
    };
    let config = load(&f.repo).unwrap();
    let nobody = Settings {
        worker_command: vec![],
        worker_timeout: Duration::ZERO,
        place: Place::Here,
        gate_timeout: Duration::ZERO,
        model: "x".into(),
    };
    let stops = |reason: &str| {
        let why = run_plan(&f.repo, &config, &nobody).unwrap_err();
        assert!(why.contains(reason), "{reason}: {why}");
        assert!(!f.repo.join("plan/events.jsonl").exists(), "no step started");
    };
    let unit = unit_file("holders", &[]).replace("requirements.md", "requirements/holders.toml");
    write(&f.repo, "plan/units/holders.toml", &unit);
    commit();
    stops("requirements/holders.toml: the unit 'holders' needs this file, and it is not there");
    stops("glossary.toml: the unit 'holders' needs this file, and it is not there");
    stops("plan/units/holders.toml: add \"glossary.toml\" to `inputs`");
    let one = "[[requirement]]\nid = \"R1\"\ntext = \"One holder.\"\nexample = \"a, not b.\"\nfrom = \"Round 1\"\n";
    let head = "unit = \"holders\"\ngoal = \"No lost work.\"\nconfirmed = \"2026-12-27\"\n";
    write(&f.repo, "requirements/holders.toml", &format!("{head}{one}{one}"));
    write(&f.repo, "glossary.toml", "[[term]]\nword = \"holder\"\nmeaning = \"Who may change a file.\"\n");
    write(&f.repo, "plan/units/holders.toml", &format!("{unit}inputs = [\"glossary.toml\"]\n"));
    commit();
    stops("requirements/holders.toml: two requirements have the number R1");
    write(&f.repo, "requirements/holders.toml", &format!("{head}{one}"));
    commit();
    waits_for_approval(f.run_all().units.remove(0).1);
}

#[test]
fn a_unit_waits_for_the_units_before_it_and_for_files_that_others_hold() {
    let f = Fixture::new("waits", json!({ "red-team": [KILLED], "reviewer": [[]], "implementer": ["work"] }));
    write(&f.repo, "plan/units/next.toml", &unit_file("next", &["holders"]));
    write(
        &f.repo,
        "plan/operations/task.toml",
        "id = \"task\"\nkind = \"unit-code\"\nposition = \"implementer\"\ntask = \"x\"\ninputs = []\n\
         outputs = [\"core/src/holders/spec.rs\"]\n",
    );
    git(&f.repo, &["add", "-A"]);
    git(&f.repo, &["commit", "-qm", "more"]);
    let end = f.run_all();
    assert!(matches!(&end.units[1].1, UnitEnd::Waiting(w) if w[0].operation == "holders"), "{:?}", end.units);
    // The unit or the task is first, and the other one waits for its files.
    let (unit, task) = (format!("{:?}", end.units[0].1), format!("{:?}", end.operations[0].1));
    assert!(unit.contains("Waiting") || task.contains("Waiting"), "{unit} {task}");
}

#[test]
fn the_command_takes_the_name_of_a_unit_or_of_its_step() {
    let f =
        Fixture::new("command", json!({ "statement-writer": ["ask", "work"], "red-team": [KILLED], "reviewer": [[]] }));
    let pdd = |name: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(["run", name]).arg(&f.repo).output().unwrap();
        (out.status.code(), serde_json::from_slice::<Value>(&out.stdout).unwrap())
    };
    let (code, json) = pdd("holders");
    assert_eq!((code, &json["units"][0]["step"]), (Some(1), &json!("holders.2-statements")));
    f.answer("2-statements", "");
    let (code, json) = pdd("holders.2-statements");
    assert_eq!((code, &json["units"][0]["end"]), (Some(0), &json!("waits for your approval")));
}

fn finished(end: UnitEnd, is_merged: bool) {
    assert!(matches!(&end, UnitEnd::Finished { merged, .. } if *merged == is_merged), "{end:?}");
}

const NO_GAP: fn() -> Value = || json!({ "red-team": [KILLED], "reviewer": [[]] });

/// R2, T2 and T7: two merges, and between them the approval and the last check on top of the base branch.
#[test]
fn a_unit_is_finished_after_the_approval_and_the_merge_of_its_statements() {
    let f = Fixture::new("approve", NO_GAP());
    let end = f.run_all();
    let open = &end.approvals["holders"];
    assert_eq!(
        (open.text, open.branch.as_str(), open.said_yes, open.merged),
        (1, "pdd/statements/holders", false, false)
    );
    let read = f.statement_in(&open.branch);
    assert!(read.starts_with("// pdd-status: provisional\n// pdd-sha256: "), "{read}");
    let files = git(&f.repo, &["ls-tree", "-r", "--name-only", &open.branch]);
    assert!(files.contains("mutants/holders/") && !files.contains("decide.rs"), "the first merge has no code: {files}");

    // A yes without the merge is not enough, and the page says what is missing.
    f.decide(&["1", "approve"]);
    let end = f.run_all();
    assert!(end.approvals["holders"].said_yes && end.decisions[0].not_taken.is_none());
    waits_for_approval(end.units.into_iter().next().unwrap().1);

    f.merge("pdd/statements/holders");
    // Another unit came into the base branch, and it changed the same two lists.
    write(&f.repo, "statements/other/two.rs", "// pdd-status: frozen\n");
    write(&f.repo, "core/src/statements.rs", "pub mod two;\n");
    f.commit("core/src/lib.rs", "pub mod holders;\npub mod other;\n");
    finished(f.run(), false);
    assert!(f.statement_in("pdd/unit/holders").starts_with("// pdd-status: frozen\n// pdd-sha256: "));
    git(&f.repo, &["merge-base", "--is-ancestor", "HEAD", "pdd/unit/holders"]);
    let lists = git(&f.repo, &["show", "pdd/unit/holders:core/src/lib.rs"]);
    assert!(lists.contains("pub mod other;"), "{lists}");
    assert!(f.branch().contains(&"core/src/holders/decide.rs".to_string()));
    assert_eq!(f.steps().last().unwrap(), "7-check");

    f.merge("pdd/unit/holders");
    finished(f.run(), true);
}

/// The merge can also come first. Then the driver waits for the yes.
#[test]
fn a_merge_without_a_yes_is_no_approval() {
    let f = Fixture::new("merge-first", NO_GAP());
    waits_for_approval(f.run());
    f.merge("pdd/statements/holders");
    let end = f.run_all();
    assert!(end.approvals["holders"].merged);
    waits_for_approval(end.units.into_iter().next().unwrap().1);
    f.decide(&["1", "approve"]);
    finished(f.run(), false);
}

/// T5: a change during the run stops the implementer, and the reason goes to the statement writer.
#[test]
fn the_owner_can_send_the_unit_back_while_the_code_is_written() {
    let f = Fixture::new("change", json!({ "red-team": [KILLED], "reviewer": [[]], "implementer": ["wait", "work"] }));
    let run = std::thread::scope(|s| {
        let run = s.spawn(|| f.pdd(&["run"]));
        while !f.notes.join("holders.5-code.1.json").exists() {
            assert!(!run.is_finished());
            std::thread::sleep(Duration::from_millis(50));
        }
        f.decide(&["1", "change-statements", "--why", "A released file has no holder."]);
        run.join().unwrap().1
    });
    assert_eq!(run["decisions_taken"][0]["decision"], "change-statements");
    assert_eq!(run["units"][0]["approval"]["text"], 2);
    assert_eq!(load_record(&f.repo, "holders.5-code").unwrap().unwrap().state, "Cancelled");
    assert!(f.task("6-statements").contains("A released file has no holder."));
    let found = f.session("6-statements", 1)["found"].to_string();
    assert!(!found.contains("decide.rs"));
    // The old text is not the new one, so a yes to it does not count.
    let (code, json) = f.pdd(&["decide", "holders", "--text", "1", "approve"]);
    assert_eq!(code, Some(1));
    assert!(json["reason"].as_str().unwrap().contains("works on text 2"), "{json}");
}

#[test]
fn a_reason_for_the_statements_does_not_stop_the_spec_writer() {
    let f = Fixture::new("early", json!({ "spec-writer": ["ask"], "red-team": [KILLED], "reviewer": [[]] }));
    blocked_at(f.run(), "1-spec");
    f.decide(&["0", "change-statements", "--why", "Think of a crash."]);
    f.sessions_do(NO_GAP());
    f.answer("1-spec", "");
    waits_for_approval(f.run());
    assert!(f.task("2-statements").contains("Think of a crash.") && !f.task("3-attack").contains("crash"));
}

#[test]
fn the_owner_can_allow_all_rounds_again() {
    let f = Fixture::new("more", json!({ "red-team": ["one", "two", "three", KILLED], "reviewer": [[]] }));
    assert!(matches!(f.run(), UnitEnd::AskAfterLastRound { text: 3, .. }));
    f.decide(&["3", "more-rounds"]);
    waits_for_approval(f.run());
    assert!(f.task("8-kill").contains("three"));
}

#[test]
fn only_the_code_again_keeps_the_approval() {
    let f = Fixture::approved("redo", NO_GAP());
    finished(f.run(), false);
    f.decide(&["1", "redo-code", "--why", "Too slow."]);
    finished(f.run(), false);
    assert_eq!(f.steps()[6..], ["7-check", "8-code", "9-code-review", "10-check"]);
    assert!(f.task("8-code").contains("Too slow."));
}

/// A finished and merged unit goes through the loop again, on top of the base branch.
#[test]
fn a_merged_unit_can_be_opened_again() {
    let f = Fixture::approved("again", NO_GAP());
    finished(f.run(), false);
    f.merge("pdd/unit/holders");
    f.commit("later.md", "x\n");
    f.decide(&["1", "change-spec", "--why", "Two holders may read."]);
    waits_for_approval(f.run());
    assert!(f.task("8-spec").contains("Two holders may read."));
    assert!(f.branch().contains(&"later.md".to_string()));
    assert_eq!(f.states().last().unwrap()["loop"]["text"], 2);
}

/// The next run takes a decision before it takes up the step of the last run.
#[test]
fn a_decision_between_two_runs_ends_the_open_step() {
    let f = Fixture::new("between", json!({ "red-team": [KILLED], "reviewer": [[]], "implementer": ["ask", "work"] }));
    blocked_at(f.run(), "5-code");
    f.decide(&["1", "change-statements", "--why", "New words."]);
    f.decide(&["1", "change-spec", "--why", "New rule."]);
    let end = f.run_all();
    assert_eq!(end.decisions.iter().map(|d| d.decision.why.as_str()).collect::<Vec<_>>(), ["New rule."]);
    waits_for_approval(end.units.into_iter().next().unwrap().1);
    assert_eq!(load_record(&f.repo, "holders.5-code").unwrap().unwrap().state, "Cancelled");
    assert!(f.task("6-spec").contains("New rule."));
}

/// What another unit merged can break this one. Only the last check sees that.
#[test]
fn a_last_check_that_fails_goes_back_to_the_implementer() {
    let f = Fixture::approved("check", NO_GAP());
    f.commit("rule", "holders.8-code\n");
    finished(f.run(), false);
    assert_eq!(f.steps()[6..], ["7-check", "8-code", "9-code-review", "10-check"]);
    assert!(f.task("8-code").contains("unit-code: fail"));
}

/// At most two times, and then the owner is asked. A new commit in the base branch starts the check again.
#[test]
fn a_last_check_that_still_fails_is_a_question_for_the_owner() {
    let f = Fixture::approved("check-asks", NO_GAP());
    f.commit("never", "x\n");
    blocked_at(f.run(), "13-check");
    blocked_at(f.run(), "13-check");
    git(&f.repo, &["rm", "-q", "never"]);
    git(&f.repo, &["commit", "-qm", "allowed"]);
    finished(f.run(), false);
    assert_eq!(f.steps().last().unwrap(), "14-check");
}

/// T2: the approved text is the text that the code was proved against.
#[test]
fn a_text_that_changed_after_the_approval_stops_the_unit() {
    let f = Fixture::approved("edited", NO_GAP());
    let is_stopped = || {
        let end = f.run();
        assert!(matches!(&end, UnitEnd::Stopped(why) if why.contains("changed in your branch")), "{end:?}");
    };
    let text = f.statement_in("HEAD");
    f.commit("statements/holders/one.rs", &format!("{}\n", text.replace("// pdd-claim: One.", "// pdd-claim: Two.")));
    is_stopped();
    f.commit("statements/holders/one.rs", &format!("{text}\n"));
    f.commit("core/src/holders/spec.rs", "another spec\n");
    is_stopped();
    f.commit("core/src/holders/spec.rs", "spec holders.1-spec\n");
    finished(f.run(), false);
}

/// Proposal 0014, section 7: one page for everything that waits, and the answers go back without an agent.
#[test]
fn the_page_takes_the_approval_and_says_which_merge_is_missing() {
    let f = Fixture::new("page", NO_GAP());
    let (json, page) = f.questions("none");
    assert_eq!((json["questions"].as_u64(), page.as_str()), (Some(0), ""), "nothing ran yet");
    waits_for_approval(f.run());
    let (json, page) = f.questions("first");
    assert_eq!(json["questions"], 1);
    assert!(
        page.contains("holders-text-1") && page.contains("One.") && page.contains("pdd/statements/holders"),
        "{page}"
    );
    let page: Value = toml::from_str(&page).unwrap();
    let card = &page["question"][0]["cards"][0];
    assert_eq!((&card["claim"], &card["wrong"]), (&json!("One."), &json!("Two hold it.")), "{card}");
    assert_eq!(card["level"], "PROVEN ON CODE", "the code passed its gate before the approval");
    let protected = &page["question"][0]["protected"];
    assert!(protected["note"].as_str().unwrap().contains("first approval that pdd knows"), "{protected}");
    assert!(card["text"].as_str().unwrap().contains("by") && !card["text"].as_str().unwrap().contains("pdd-claim"));

    let (code, json) = f.take(json!([{ "question": "holders-text-1", "pick": 1, "words": {} }]));
    assert_eq!((code, &json["taken"][0]["given"]["decision"]), (Some(0), &json!("approve")), "{json}");
    let (json, _) = f.questions("second");
    assert_eq!(json["questions"], 0, "a decision that waits for the run is not asked again");
    assert_eq!(json["merges"][0], "You approved the statements of holders. Merge the branch pdd/statements/holders.");
    f.merge("pdd/statements/holders");
    finished(f.run(), false);
    let (json, _) = f.questions("third");
    assert_eq!(json["merges"], json!(["Read the finished unit holders, and merge the branch pdd/unit/holders."]));
    f.merge("pdd/unit/holders");
    assert_eq!(f.questions("fourth").0["merges"], json!([]));
}

#[test]
fn an_old_page_changes_nothing() {
    let f = Fixture::new("old-page", NO_GAP());
    waits_for_approval(f.run());
    let why = json!([{ "question": "holders-text-1", "pick": 2, "words": { "why": "Say \"free\" too." } }]);
    assert_eq!(f.take(why).0, Some(0));
    waits_for_approval(f.run());
    assert!(f.task("7-statements").contains("Say \"free\" too."));
    let (code, json) = f.take(json!([{ "question": "holders-text-1", "pick": 1 }]));
    assert_eq!((code, &json["taken"]), (Some(1), &json!([])));
    assert!(json["not_taken"][0].as_str().unwrap().contains("not open any more"), "{json}");
}

/// All findings of a block need a decision, and the page never offers what the core would refuse.
#[test]
fn the_page_takes_a_question_and_the_findings_of_a_review() {
    let f = Fixture::new(
        "findings",
        json!({
            "spec-writer": ["ask", "work"], "question": "May two hold it?", "red-team": [KILLED], "reviewer": [["odd", "strange"], []]
        }),
    );
    blocked_at(f.run(), "1-spec");
    let (_, page) = f.questions("question");
    assert!(page.contains("May two hold it?"), "{page}");
    let block = load_record(&f.repo, "holders.1-spec").unwrap().unwrap().phase;
    let id = format!("holders.1-spec-block-{block}");
    assert_eq!(f.take(json!([{ "question": id, "pick": 0, "words": { "text": " " } }])).0, Some(1), "no words");
    assert_eq!(f.take(json!([{ "question": id, "pick": 0, "words": { "text": "Never two." } }])).0, Some(0));
    blocked_at(f.run(), "4-statement-review");
    assert!(f.session("1-spec", 2)["brief"].to_string().contains("Never two."));

    let (json, page) = f.questions("findings");
    assert_eq!(json["questions"], 2);
    assert!(page.contains("strange") && !page.contains("Yes, but later."), "pdd.toml allows no deferral: {page}");
    let block = load_record(&f.repo, "holders.4-statement-review").unwrap().unwrap().phase;
    let answer = |n: u32, pick: u32, words: Value| json!({ "question": format!("holders.4-statement-review-block-{block}-finding-{n}"), "pick": pick, "words": words });
    let (code, json) = f.take(json!([answer(1, 1, json!({}))]));
    assert!(code == Some(1) && json["not_taken"][0].as_str().unwrap().contains("1 of 2 findings"), "{json}");
    let clause = json!({ "clause": "requirements.md" });
    assert_eq!(f.take(json!([answer(1, 2, clause.clone()), answer(2, 2, clause)])).0, Some(0));
    waits_for_approval(f.run());
}

#[test]
fn the_page_asks_after_the_last_round() {
    let f = Fixture::new("rounds-page", json!({ "red-team": ["one", "two", "three", KILLED], "reviewer": [[]] }));
    f.run();
    assert!(f.questions("rounds").1.contains("holders-rounds-3"));
    assert_eq!(f.take(json!([{ "question": "holders-rounds-3", "pick": 1 }])).0, Some(0));
    waits_for_approval(f.run());
}

/// A page in the repository would look like a change by a session.
#[test]
fn the_page_is_never_written_into_the_repository() {
    let f = Fixture::new("inside", NO_GAP());
    waits_for_approval(f.run());
    for dir in ["here", "plan/here", "../repo/here"] {
        let (code, json) = f.pdd(&["questions", dir]);
        assert!(code == Some(1) && json["reason"].as_str().unwrap().contains("in the repository"), "{json}");
    }
}

/// With a limit in `pdd.toml`, a finding can wait, and the page allows only the days that the core accepts.
#[test]
fn the_page_offers_a_later_day_only_up_to_the_limit() {
    let f = Fixture::new("later", json!({ "red-team": [KILLED], "reviewer": [["odd"], []] }));
    let config = fs::read_to_string(f.repo.join("pdd.toml")).unwrap();
    f.commit("pdd.toml", &format!("{config}[review]\nmax_deferral_days = 3\n"));
    blocked_at(f.run(), "4-statement-review");
    let page: Value = toml::from_str(&f.questions("later").1).unwrap();
    let question = &page["question"][0];
    assert_eq!(question["alternatives"][2], "Yes, but later.");
    let due = &question["asks"]["3"][1];
    let answer = |day: &Value| json!([{ "question": question["id"], "pick": 3, "words": { "reason": "First the rest.", "due": day } }]);
    assert_eq!(f.take(answer(&json!("2099-01-01"))).0, Some(1));
    let (code, json) = f.take(answer(&due["max"]));
    assert_eq!((code, &json["taken"][0]["answer"]), (Some(0), &json!("applied")), "{json}");
}

/// Proposal 0020: the page shows the level that the evidence gives, and never a stronger one.
#[test]
fn a_statement_is_proven_on_the_model_only_until_the_code_passed() {
    let mut sessions = NO_GAP();
    sessions["implementer"] = json!(["ask", "work"]);
    let f = Fixture::new("level", sessions);
    blocked_at(f.run(), "5-code");
    let page: Value = toml::from_str(&f.questions("level").1).unwrap();
    let cards: Vec<&Value> = page["question"].as_array().unwrap().iter().filter_map(|q| q.get("cards")).collect();
    assert_eq!((cards.len(), &cards[0][0]["level"]), (1, &json!("PROVEN ON MODEL")), "{page}");
}

/// Proposal 0014, section 7, "Ask early". The names are against the order, so an order by name alone fails.
#[test]
fn a_short_task_starts_before_a_unit_that_needs_the_owner_later() {
    let f = Fixture::new("early-task", NO_GAP());
    f.with_one_session_and_the_operation("write-help");
    waits_for_approval(f.run());
    assert_eq!(load_record(&f.repo, "write-help").unwrap().unwrap().state, "Done");
    assert_eq!(f.started()[..3], ["write-help", "holders.1-spec", "holders.2-statements"]);
}

#[test]
fn a_unit_that_is_almost_at_the_approval_goes_on_before_a_new_task_starts() {
    let f = Fixture::new("early-unit", json!({ "red-team": [KILLED], "reviewer": [["it is odd"], []] }));
    blocked_at(f.run(), "4-statement-review");
    f.with_one_session_and_the_operation("a-new-task");
    let before = f.started().len();
    f.answer(
        "4-statement-review",
        "findings = [{ number = 1, decision = \"rejected\", clause = \"the unit file\" }]\n",
    );
    waits_for_approval(f.run());
    assert_eq!(load_record(&f.repo, "a-new-task").unwrap().unwrap().state, "Done");
    // The code and the new task need the owner equally soon, so the name decides.
    assert_eq!(
        f.started()[before..],
        ["holders.4-statement-review", "a-new-task", "holders.5-code", "holders.6-code-review"]
    );
}

#[test]
fn the_page_lists_what_changed_in_the_protected_files_since_the_last_approval() {
    let f = Fixture::approved("protected", NO_GAP());
    finished(f.run(), false);
    f.merge("pdd/unit/holders");
    let shown = |page: String| toml::from_str::<Value>(&page).unwrap()["question"][0]["protected"].clone();

    // Another text of the same unit. Only its own statements changed since the yes, and they are on the cards.
    f.decide(&["1", "change-spec", "--why", "Say more."]);
    waits_for_approval(f.run());
    let said = shown(f.questions("nothing").1);
    assert_eq!(said["files"], json!([]), "{said}");
    assert!(said["note"].as_str().unwrap().starts_with("Nothing changed since your last approval"), "{said}");

    let project = fs::read_to_string(f.repo.join("pdd.toml")).unwrap();
    f.commit("pdd.toml", &format!("{project}[protected]\npaths = [\"law.md\", \"docs/law/\"]\n"));
    f.commit("notes.md", "Nothing depends on it.\n");
    f.commit("docs/law/loans.md", "One book.\n");
    f.commit("docs/lawyers.md", "Nobody.\n");
    f.commit("gate.sh", "exit 0\n");
    f.commit(".pdd/controls/unit-code/refused/IS_CONTROL", "y\n");
    f.commit("statements/holders/one.rs", "// pdd-claim: Something else.\n");
    let said = shown(f.questions("some").1);
    let lines = |paths: [&str; 5]| json!(paths.map(|p| format!("{p}: {p}")));
    assert_eq!(
        said["files"],
        lines([
            ".pdd/controls/unit-code/refused/IS_CONTROL",
            "docs/law/loans.md",
            "gate.sh",
            "pdd.toml",
            "statements/holders/one.rs",
        ])
    );
}

// ---------------------------------------------------------------- The text of a pull request (proposal 0021, part 5)

/// What `pdd pull-request` says, with the text in place of its file.
fn pull_request(f: &Fixture) -> (Value, String) {
    let (code, json) = f.pdd(&["pull-request", "holders"]);
    let Some(file) = json["text"].as_str() else {
        assert_eq!(code, Some(1), "{json}");
        return (json, String::new());
    };
    let text = fs::read_to_string(file).unwrap();
    fs::remove_dir_all(Path::new(file).parent().unwrap()).unwrap();
    (json, text)
}

#[test]
fn a_unit_has_one_pull_request_for_its_statements_and_one_for_its_code() {
    let f = Fixture::new("pull-request", NO_GAP());
    assert!(pull_request(&f).0["reason"].as_str().unwrap().contains("did not start"));
    waits_for_approval(f.run());
    let (json, text) = pull_request(&f);
    assert_eq!(
        (json["branch"].as_str(), json["title"].as_str()),
        (Some("pdd/statements/holders"), Some("Unit holders: the statements"))
    );
    for part in [
        "type `pdd decide holders --text 1 approve`",
        "| Nothing yet |",
        "- PROVEN ON MODEL: One. (`statements/holders/one.rs`)",
        "no code",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(!text.contains("PROVEN ON CODE"), "{text}");
    f.decide(&["1", "approve"]);
    f.merge("pdd/statements/holders");
    assert!(pull_request(&f).0["reason"].as_str().unwrap().contains("already"));
    finished(f.run(), false);
    let (json, text) = pull_request(&f);
    assert_eq!(
        (json["branch"].as_str(), json["title"].as_str()),
        (Some("pdd/unit/holders"), Some("Unit holders: the code"))
    );
    let words = "No program checked them:\n\n- The code is new. Fixes \\#1, @\u{200b}owner &lt;b&gt;\n";
    for part in [
        "Your approval of the statements, text 1",
        "- PROVEN ON CODE: One.",
        words,
        "not sure about this: Is it fast?",
        "no squash",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    f.merge("pdd/unit/holders");
    assert!(pull_request(&f).0["reason"].as_str().unwrap().contains("already"));
}

#[test]
fn a_stuck_task_waits_for_a_unit_until_its_code_is_merged() {
    let sessions =
        json!({ "red-team": [KILLED], "reviewer": [[]], "implementer": ["ask", "work"], "planner": ["holders"] });
    let f = Fixture::new("planner", sessions);
    f.with_one_session_and_the_operation("report");
    f.commit(".claude/agents/planner.md", "You are the planner.\n");
    let waits = |end: &PlanEnd| matches!(&end.operations[0].1, RunEnd::Waiting(w) if w.len() == 1 && w[0].operation == "holders");
    let end = f.run_all();
    assert!(waits(&end), "{:?}", end.operations);
    f.decide(&["1", "approve"]);
    f.merge("pdd/statements/holders");
    let end = f.run_all();
    assert!(waits(&end), "the code is not merged yet: {:?}", end.operations);
    f.merge("pdd/unit/holders");
    let end = f.run_all();
    assert!(matches!(end.operations[0].1, RunEnd::Done { .. }), "{:?}", end.operations);
    assert!(f.session("5-code", 1)["brief"]["operation"] == "holders.5-code");
    let last: Value = serde_json::from_slice(&fs::read(f.notes.join("report.3.json")).unwrap()).unwrap();
    assert!(
        last["found"].as_array().unwrap().contains(&json!("core/src/holders/decide.rs")),
        "it starts on top of the unit: {last}"
    );
}
