//! The command `pdd check` on small repositories: what it prints about the plan, and its exit code.

use serde_json::{json, Value};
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

/// A repository with a good configuration and one operation file for each pair of an id and its `after`, all in one commit.
fn repository(test: &str, operations: &[(&str, &[&str])]) -> PathBuf {
    let repo = std::env::temp_dir().join(format!("pdd-check-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(repo.join(".pdd/gates")).unwrap();
    fs::create_dir_all(repo.join(".pdd/controls/no-no/says-no")).unwrap();
    fs::write(
        repo.join("pdd.toml"),
        "[budgets.retries]\ncode = 0\n[humans.owner]\ntime_zone = \"UTC\"\n[review]\nmax_deferral_days = 30\n\
         [pool]\nsessions = 1\n[worker]\ncommand = [\"true\"]\ntimeout_seconds = 60\n",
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

/// What `pdd check` prints, and its exit code.
fn check(repo: &Path) -> (Value, Option<i32>) {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("check").arg(repo).output().unwrap();
    (serde_json::from_slice(&out.stdout).unwrap(), out.status.code())
}

/// The reason of the only problem, which must be about the plan.
fn reason_against_plan(repo: &Path) -> String {
    let (said, code) = check(repo);
    assert_eq!((&said["start"], code), (&json!("stop"), Some(1)), "{said}");
    assert_eq!(said.get("plan"), None);
    let problems = said["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{said}");
    assert_eq!(problems[0]["file"], "plan/operations");
    problems[0]["reason"].as_str().unwrap().to_string()
}

#[test]
fn a_good_plan_is_printed_in_the_order_in_which_it_can_run() {
    // The names are against the order of the plan, so an order by name alone fails.
    let (said, code) = check(&repository("good", &[("a", &["c"]), ("b", &[]), ("c", &["b"])]));
    assert_eq!(code, Some(0), "{said}");
    let kinds = json!([{ "kind": "code", "gates": ["no-no"], "retries": 0 }]);
    assert_eq!(said, json!({ "start": "ok", "kinds": kinds, "plan": ["b", "c", "a"] }));
}

#[test]
fn a_repository_without_operation_files_has_an_empty_plan() {
    let (said, code) = check(&repository("none", &[]));
    assert_eq!((&said["start"], &said["plan"], code), (&json!("ok"), &json!([]), Some(0)), "{said}");
}

#[test]
fn an_operation_that_waits_for_an_unknown_one_is_a_problem() {
    let why = reason_against_plan(&repository("unknown", &[("a", &["x"]), ("b", &[])]));
    assert!(why.contains("'a' waits for 'x', which is not in the plan") && !why.contains("'b'"), "{why}");
}

#[test]
fn two_operations_that_wait_for_each_other_are_a_problem() {
    let why = reason_against_plan(&repository("circle", &[("a", &["b"]), ("b", &["a"]), ("c", &[])]));
    assert!(why.contains("'a' is in or behind a circle: it waits for b"), "{why}");
    assert!(why.contains("'b' is in or behind a circle: it waits for a") && !why.contains("'c'"), "{why}");
}

#[test]
fn a_problem_of_the_configuration_does_not_hide_one_of_the_plan() {
    let repo = repository("both", &[("a", &["x"])]);
    fs::write(repo.join("pdd.toml"), "no TOML").unwrap();
    let (said, code) = check(&repo);
    let files: Vec<&str> = said["problems"].as_array().unwrap().iter().map(|p| p["file"].as_str().unwrap()).collect();
    assert_eq!(code, Some(1));
    assert!(files.iter().any(|f| f.ends_with("pdd.toml")) && files.last() == Some(&"plan/operations"), "{said}");
}
