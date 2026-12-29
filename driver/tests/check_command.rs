//! `pdd check` as a person runs it: the program itself, in a small git repository that each test makes. The configuration is
//! always good, so what differs is the plan.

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
    ).unwrap();
    fs::write(
        repo.join(".pdd/gates/no-no.toml"),
        "name = \"no-no\"\nkinds = [\"code\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
         command = [\"sh\", \"-c\", \"if grep -qx no *.txt; then exit 1; fi\"]\ninputs = []\n\
         negative_controls = [\"says-no\"]\n",
    ).unwrap();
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

/// Run `pdd check` in the repository, and give its exit code and the JSON that it printed.
fn check(repo: &Path) -> (Option<i32>, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("check").current_dir(repo).output().unwrap();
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
    let files: Vec<&str> = printed["problems"].as_array().unwrap().iter().map(|p| p["file"].as_str().unwrap()).collect();
    assert_eq!(code, Some(1));
    assert!(files.iter().any(|f| f.ends_with("pdd.toml")) && files.contains(&"plan/operations"), "{printed}");
}
