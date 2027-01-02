//! `pdd check` as a person runs it: the program itself, in a small git repository that each test makes. The configuration is
//! good, so what differs is the plan. Only the tests with "wrong_configuration" in their names, and
//! `a_retry_budget_that_is_too_high_is_one_problem_of_the_configuration`, break it on purpose.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// A repository with one gate and these operations, each one with the ids that it waits for. Everything is in one commit.
fn repository(test: &str, operations: &[(&str, &[&str])]) -> PathBuf {
    let repo = std::env::temp_dir().join(format!("pdd-check-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(repo.join(".pdd/gates")).unwrap();
    fs::create_dir_all(repo.join(".pdd/controls/no-no/says-no")).unwrap();
    fs::write(
        repo.join("pdd.toml"),
        "[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = \"UTC\"\n[review]\nmax_deferral_days = 30\n\
         [worker]\ncommand = [\"true\"]\ntimeout_seconds = 60\n",
    )
    .unwrap();
    fs::write(
        repo.join(".pdd/gates/no-no.toml"),
        "name = \"no-no\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"if grep -qx no *.txt; then exit 1; fi\"]\ninputs = []\n\
         negative_controls = [\"says-no\"]\n",
    )
    .unwrap();
    fs::write(repo.join(".pdd/controls/no-no/says-no/x.txt"), "no\n").unwrap();
    for (id, after) in operations {
        fs::create_dir_all(repo.join("plan/operations")).unwrap();
        let text = format!(
            "id = \"{id}\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"Write yes.\"\n\
             inputs = []\noutputs = [\"{id}.txt\"]\nafter = {after:?}\n"
        );
        fs::write(repo.join(format!("plan/operations/{id}.toml")), text).unwrap();
    }
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "fixture"]);
    repo
}

/// A repository with the operation `a`, after `new` replaced `old` in its file.
fn repository_with_a_mistake(test: &str, old: &str, new: &str) -> PathBuf {
    let repo = repository(test, &[("a", &[])]);
    let file = repo.join("plan/operations/a.toml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains(old), "{text}");
    fs::write(&file, text.replace(old, new)).unwrap();
    git(&repo, &["commit", "-qam", "a mistake"]);
    repo
}

/// Run `pdd check` in the repository, and give its exit code and the JSON that it printed.
fn check(repo: &Path) -> (Option<i32>, Value) {
    pdd(repo, "check")
}

fn pdd(repo: &Path, command: &str) -> (Option<i32>, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg(command).current_dir(repo).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    (out.status.code(), serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}")))
}

fn stops_with(plan_problem: &str) -> (Option<i32>, Value) {
    (Some(1), json!({ "start": "stop", "problems": [{ "file": "plan/operations", "reason": plan_problem }] }))
}

#[test]
fn a_good_plan_is_printed_in_the_order_in_which_it_can_run() {
    let repo = repository("good", &[("a", &["b", "c"]), ("b", &[]), ("c", &[])]);
    let kinds = json!([{ "kind": "code", "gates": ["no-no"], "retries": 0 }]);
    assert_eq!(check(&repo), (Some(0), json!({ "start": "ok", "kinds": kinds, "plan": ["b", "c", "a"] })));
}

#[test]
fn a_repository_without_operation_files_is_good() {
    let (code, printed) = check(&repository("no-plan", &[]));
    assert_eq!((code, &printed["start"], &printed["plan"]), (Some(0), &json!("ok"), &json!([])));
}

#[test]
fn an_operation_that_waits_for_an_unknown_one_is_a_problem() {
    let repo = repository("unknown", &[("a", &["x"])]);
    let reason = "the plan has no order in which it can run: 'a' waits for 'x', which is not in the plan";
    assert_eq!(check(&repo), stops_with(reason));
}

#[test]
fn two_operations_that_wait_for_each_other_are_a_problem() {
    let repo = repository("circle", &[("a", &["b"]), ("b", &["a"])]);
    let reason = "the plan has no order in which it can run: 'a' is in or behind a circle: it waits for b; \
                  'b' is in or behind a circle: it waits for a";
    assert_eq!(check(&repo), stops_with(reason));
}

#[test]
fn a_wrong_configuration_does_not_hide_a_problem_of_the_plan() {
    let repo = repository("both", &[("a", &["x"])]);
    fs::write(repo.join("pdd.toml"), "not_a_field = 1\n").unwrap();
    let (code, printed) = check(&repo);
    let files: Vec<&str> =
        printed["problems"].as_array().unwrap().iter().map(|p| p["file"].as_str().unwrap()).collect();
    assert_eq!(code, Some(1));
    assert!(files.iter().any(|f| f.ends_with("pdd.toml")) && files.contains(&"plan/operations"), "{printed}");
}

/// Every file below `dir`, with its content.
fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for path in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
        if path.is_dir() {
            found.extend(contents(&path))
        } else {
            found.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
    found
}

/// `pdd check` finds one mistake, says that it is in `file`, writes nothing, and `pdd run` stops for the same reason.
fn both_commands_stop_with_a_problem_in(repo: &Path, file: &str, reason: &str) {
    let before = contents(&repo.join("plan"));
    let problems = json!([{ "file": file, "reason": reason }]);
    assert_eq!(check(repo), (Some(1), json!({ "start": "stop", "problems": problems })));
    assert_eq!(contents(&repo.join("plan")), before, "pdd check wrote a file");
    assert_eq!(pdd(repo, "run"), (Some(1), json!({ "end": "error", "reason": reason })));
}

fn both_commands_stop_with(repo: &Path, reason: &str) {
    both_commands_stop_with_a_problem_in(repo, "plan/operations/a.toml", reason);
}

#[test]
fn a_kind_that_no_gate_or_budget_names_is_a_problem() {
    let repo = repository_with_a_mistake("kind", "\"code\"", "\"cod\"");
    both_commands_stop_with(&repo, "no gate or budget names the kind 'cod'");
}

#[test]
fn a_path_outside_the_repository_is_a_problem() {
    let repo = repository_with_a_mistake("path", "a.txt", "../x");
    both_commands_stop_with(
        &repo,
        "the operation 'a': the entry '../x' does not name a file or a directory of the repository",
    );
}

/// Git does not even start with such a path, so without a check of its own this looks like a damaged repository.
#[test]
fn a_path_with_a_nul_byte_is_a_problem_of_the_operation_file() {
    let reason = r#"the operation 'a': the entry "a\0.txt" has a NUL byte, and no path can have one"#;
    let output = repository_with_a_mistake("nul-output", "a.txt", r"a\u0000.txt");
    both_commands_stop_with(&output, reason);
    let input = repository_with_a_mistake("nul-input", "inputs = []", r#"inputs = ["a\u0000.txt"]"#);
    both_commands_stop_with(&input, reason);
}

#[test]
fn a_file_of_the_driver_is_a_problem() {
    let repo = repository_with_a_mistake("own-file", "a.txt", ".pdd/brief.json");
    both_commands_stop_with(&repo, "the operation 'a' names .pdd/brief.json, where the driver puts a file of its own");
}

/// Commit everything and run the operation `a`. The worker writes no result file, so `a` ends Blocked, and its record stays.
/// Gives what the run printed.
fn run_until_a_has_a_record(repo: &Path) -> Value {
    // A run needs the agent files, and this machine may not have the plugin.
    fs::create_dir_all(repo.join(".claude/agents")).unwrap();
    for position in ["implementer", "reviewer"] {
        fs::write(repo.join(format!(".claude/agents/{position}.md")), "Do the task.\n").unwrap();
    }
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", "the agent files"]);
    let (_, ran) = pdd(repo, "run");
    assert!(repo.join("plan/ops/a.json").is_file(), "{ran}");
    ran
}

/// The record of an operation that ran keeps its kind, so its file cannot name another one.
#[test]
fn another_kind_for_an_operation_that_already_ran_is_a_problem() {
    let repo = repository("ran", &[("a", &[])]);
    let config = fs::read_to_string(repo.join("pdd.toml")).unwrap();
    fs::write(repo.join("pdd.toml"), config.replace("code = 0\n", "code = 0\ndocs = 0\n")).unwrap();
    let ran = run_until_a_has_a_record(&repo);
    assert_eq!(check(&repo).0, Some(0), "an operation that ran is no mistake by itself: {ran}");
    let file = repo.join("plan/operations/a.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("\"code\"", "\"docs\"")).unwrap();
    git(&repo, &["commit", "-qm", "another kind", "plan/operations/a.toml"]);
    both_commands_stop_with(&repo, "the operation 'a' is of the kind 'code'");
}

/// Both commands read the records before they check the operations.
#[test]
fn a_record_that_cannot_be_read_is_a_problem_in_plan_ops() {
    let repo = repository("broken-record", &[("a", &[])]);
    fs::create_dir_all(repo.join("plan/ops")).unwrap();
    fs::write(repo.join("plan/ops/a.json"), "{\n").unwrap();
    let (code, printed) = check(&repo);
    let problems = printed["problems"].as_array().unwrap();
    assert_eq!((code, problems.len(), &problems[0]["file"]), (Some(1), 1, &json!("plan/ops")), "{printed}");
    let reason = problems[0]["reason"].as_str().unwrap();
    let same = "plan/ops/a.json: EOF while parsing an object at line 2 column 0";
    assert!(reason.ends_with(same), "{reason}");
    // The two commands write the path of the repository in different ways.
    let (code, printed) = pdd(&repo, "run");
    assert!(code == Some(1) && printed["reason"].as_str().unwrap().ends_with(same), "{printed}");
}

#[test]
fn a_record_that_cannot_be_read_does_not_hide_a_problem_of_the_operation_files() {
    let repo = repository_with_a_mistake("broken-both", "task =", "tsk =");
    fs::create_dir_all(repo.join("plan/ops")).unwrap();
    fs::write(repo.join("plan/ops/a.json"), "{\n").unwrap();
    let (code, printed) = check(&repo);
    let files: Vec<&str> =
        printed["problems"].as_array().unwrap().iter().map(|p| p["file"].as_str().unwrap()).collect();
    assert_eq!((code, files), (Some(1), vec!["plan/operations", "plan/ops"]), "{printed}");
}

/// The records come with the log of their steps, so both commands read the log too.
#[test]
fn a_damaged_log_is_a_problem_in_plan_events_jsonl() {
    let repo = repository("broken-log", &[("a", &[])]);
    let ran = run_until_a_has_a_record(&repo);
    assert_eq!(check(&repo).0, Some(0), "{ran}");
    fs::write(repo.join("plan/events.jsonl"), "{\n").unwrap();
    let (code, printed) = check(&repo);
    let problems = printed["problems"].as_array().unwrap();
    assert_eq!((code, problems.len(), &problems[0]["file"]), (Some(1), 1, &json!("plan/events.jsonl")), "{printed}");
    assert!(problems[0]["reason"].as_str().unwrap().contains("plan/events.jsonl: "), "{printed}");
}

#[test]
fn a_retry_budget_that_is_too_high_is_one_problem_of_the_configuration() {
    let repo = repository("budget", &[("a", &[]), ("b", &[])]);
    let config = fs::read_to_string(repo.join("pdd.toml")).unwrap();
    fs::write(repo.join("pdd.toml"), config.replace("code = 0", "code = 300")).unwrap();
    let reason = "the retry budget of 'code' is 300, more than the machine's 255";
    both_commands_stop_with_a_problem_in(&repo, "pdd.toml", reason);
}

#[test]
fn every_mistake_of_the_plan_is_printed() {
    let repo = repository_with_a_mistake("two", "\"code\"", "\"cod\"");
    let file = repo.join("plan/operations/a.toml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("a.txt", "../x")).unwrap();
    fs::write(repo.join("plan/operations/b.toml"), text.replace("\"a\"", "\"b\"")).unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "more mistakes"]);
    let (code, printed) = check(&repo);
    let files: Vec<&str> =
        printed["problems"].as_array().unwrap().iter().map(|p| p["file"].as_str().unwrap()).collect();
    assert_eq!(
        (code, files),
        (Some(1), vec!["plan/operations/a.toml", "plan/operations/a.toml", "plan/operations/b.toml"])
    );
}

#[test]
fn a_wrong_configuration_does_not_hide_a_wrong_path() {
    let repo = repository_with_a_mistake("both-path", "a.txt", "../x");
    fs::write(repo.join("pdd.toml"), "not_a_field = 1\n").unwrap();
    let (code, printed) = check(&repo);
    let files: Vec<&str> =
        printed["problems"].as_array().unwrap().iter().map(|p| p["file"].as_str().unwrap()).collect();
    assert_eq!(code, Some(1));
    assert!(files.iter().any(|f| f.ends_with("pdd.toml")) && files.contains(&"plan/operations/a.toml"), "{printed}");
}

#[test]
fn a_repository_without_a_commit_has_an_empty_plan() {
    let repo = repository("no-commit", &[]);
    fs::remove_dir_all(repo.join(".git")).unwrap();
    git(&repo, &["init", "-q"]);
    let (code, printed) = check(&repo);
    assert_eq!((code, &printed["start"], &printed["plan"]), (Some(0), &json!("ok"), &json!([])), "{printed}");
    assert!(!repo.join("plan").exists(), "pdd check wrote a file");
}

/// `pdd check` finds only that git cannot read the last commit. It says so in its own words, and git prints nothing.
fn stops_because_git_cannot_read_the_last_commit(repo: &Path) {
    let reason = "git cannot read the last commit, so pdd cannot read the plan: 'git fsck' can show what is damaged";
    stops_only_with_a_problem_of_the_repository(repo, reason);
}

fn stops_only_with_a_problem_of_the_repository(repo: &Path, reason: &str) {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("check").current_dir(repo).output().unwrap();
    let stop = json!({ "start": "stop", "problems": [{ "file": ".", "reason": reason }] });
    assert_eq!((out.status.code(), serde_json::from_slice::<Value>(&out.stdout).unwrap()), (Some(1), stop));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

#[test]
fn a_commit_that_git_cannot_read_is_a_problem() {
    let repo = repository("lost-commit", &[]);
    fs::remove_dir_all(repo.join(".git/objects")).unwrap();
    fs::create_dir_all(repo.join(".git/objects")).unwrap();
    stops_because_git_cannot_read_the_last_commit(&repo);
}

/// Git still has the commit itself here, but not the file of the operation in it.
#[test]
fn an_operation_file_that_git_lost_is_a_problem_of_the_commit() {
    let repo = repository("lost-file", &[("a", &[])]);
    lose(&repo, "HEAD:plan/operations/a.toml");
    stops_because_git_cannot_read_the_last_commit(&repo);
}

/// Git can read every operation file here, but not a directory in which two of them have an output. That is one problem, and
/// it is not in their files.
#[test]
fn a_directory_of_an_output_that_git_lost_is_one_problem_of_the_commit() {
    let repo = repository("lost-directory", &[("a", &[]), ("b", &[])]);
    commit_outputs_in_src_sub(&repo, &["a", "b"]);
    assert_eq!(check(&repo).0, Some(0));
    lose(&repo, "HEAD:src");
    stops_because_git_cannot_read_the_last_commit(&repo);
}

/// The paths of an operation that ran are checked in the commit from which it started, and that can be an older one.
#[test]
fn a_directory_that_git_lost_from_an_older_commit_is_a_problem_of_that_commit() {
    let repo = repository("lost-old-directory", &[("a", &[])]);
    commit_outputs_in_src_sub(&repo, &["a"]);
    run_until_a_has_a_record(&repo);
    let record: Value = serde_json::from_str(&fs::read_to_string(repo.join("plan/ops/a.json")).unwrap()).unwrap();
    let base = record["base"].as_str().unwrap();
    fs::write(repo.join("src/sub/a.rs"), "new\n").unwrap();
    git(&repo, &["commit", "-qm", "another src", "src"]);
    assert_eq!(check(&repo).0, Some(0));
    lose(&repo, &format!("{base}:src"));
    let reason = format!(
        "git cannot read the commit {base}, from which the operation 'a' started, so pdd cannot check its outputs: \
         'git fsck' can show what is damaged"
    );
    stops_only_with_a_problem_of_the_repository(&repo, &reason);
}

/// Give each operation the output `src/sub/<id>.rs`, and commit that file too.
fn commit_outputs_in_src_sub(repo: &Path, ids: &[&str]) {
    fs::create_dir_all(repo.join("src/sub")).unwrap();
    for id in ids {
        fs::write(repo.join(format!("src/sub/{id}.rs")), "old\n").unwrap();
        let file = repo.join(format!("plan/operations/{id}.toml"));
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text.replace(&format!("{id}.txt"), &format!("src/sub/{id}.rs"))).unwrap();
    }
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", "outputs in src/sub"]);
}

/// Delete the object that `name` stands for from git, such as `HEAD:src`.
fn lose(repo: &Path, name: &str) {
    let out = Command::new("git").args(["rev-parse", "--verify", name]).current_dir(repo).output().unwrap();
    let hash = String::from_utf8(out.stdout).unwrap();
    let (start, rest) = hash.trim().split_at(2);
    fs::remove_file(repo.join(".git/objects").join(start).join(rest)).unwrap();
}

#[test]
fn a_computer_without_git_is_told_that_git_did_not_start() {
    let repo = repository("no-program", &[]);
    let empty = repo.join("empty");
    fs::create_dir(&empty).unwrap();
    let out =
        Command::new(env!("CARGO_BIN_EXE_pdd")).arg("check").current_dir(&repo).env("PATH", &empty).output().unwrap();
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    let problems = printed["problems"].as_array().unwrap();
    assert_eq!((out.status.code(), problems.len(), &problems[0]["file"]), (Some(1), 1, &json!(".")), "{printed}");
    let reason = problems[0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("git did not start, and pdd needs it to read the plan: "), "{reason}");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

#[test]
fn a_directory_without_a_git_repository_is_told_what_is_missing() {
    let repo = repository("no-git", &[]);
    fs::remove_dir_all(repo.join(".git")).unwrap();
    let (code, printed) = check(&repo);
    let reason = printed["problems"][0]["reason"].as_str().unwrap();
    assert_eq!((code, &printed["problems"][0]["file"]), (Some(1), &json!(".")), "{printed}");
    assert!(
        reason.starts_with("pdd reads the plan from the last commit of a git repository, and git finds none here"),
        "{reason}"
    );
}
