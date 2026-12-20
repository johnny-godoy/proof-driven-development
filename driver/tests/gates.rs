//! The gate runner on the tiny repository in `fixtures/gate-runner/` (proposal 0009, step 3).
//!
//! Each test copies the fixture to its own directory, because some tests change a control or read a counter file.
//! The rejecting gates append one line to `<copy>/counter` each time they run on a control, so a test can count the
//! control runs.

use pdd_core::gate_plan::spec::{GateResult, Verdict};
use pdd_driver::config::{load, GateFile};
use pdd_driver::gates::{adapter, result_name, run_gate, run_kind, KindRun, Outcome, Places};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_millis(300);

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A fresh copy of the fixture repository for one test.
fn fixture(test: &str) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gate-runner");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gate-runner").join(test);
    let _ = fs::remove_dir_all(&to);
    copy_dir(&from, &to);
    to
}

fn gates(repo: &Path) -> Vec<GateFile> {
    load(repo).expect("the fixture passes the schema check").gates
}

fn run(repo: &Path, kind: &str) -> KindRun {
    let candidate = repo.join("candidate");
    let controls = repo.join("controls");
    let record = repo.join("record/controls.json");
    let places = Places { candidate: &candidate, controls_root: &controls, record: &record, timeout: TIMEOUT };
    run_kind(&gates(repo), kind, &places).expect("the core gives a plan")
}

fn names(r: &[GateResult]) -> Vec<&'static str> {
    r.iter().map(result_name).collect()
}

fn verdict_name(v: &Verdict) -> &'static str {
    match v {
        Verdict::Pass => "pass",
        Verdict::Fail => "fail",
    }
}

fn control_runs(repo: &Path) -> usize {
    fs::read_to_string(repo.join("counter")).map(|t| t.lines().count()).unwrap_or(0)
}

#[test]
fn the_adapter_maps_exit_zero_to_pass_other_codes_to_fail_and_the_rest_to_unknown() {
    let repo = fixture("mapping");
    let all = gates(&repo);
    let gate = |name: &str| all.iter().find(|g| g.name == name).unwrap();
    let dir = repo.join("candidate");
    let started = Instant::now();
    let results = vec![
        run_gate(gate("accepts-all"), &dir, TIMEOUT),
        run_gate(gate("exits-one"), &dir, TIMEOUT),
        run_gate(gate("sleeps"), &dir, TIMEOUT),
        run_gate(gate("no-such-program"), &dir, TIMEOUT),
    ];
    assert_eq!(names(&results), vec!["pass", "fail", "unknown", "unknown"]);
    assert!(started.elapsed() < Duration::from_secs(3), "the timeout did not stop `sleep 5`");
}

#[test]
fn the_adapter_maps_a_signal_to_unknown() {
    assert_eq!(result_name(&adapter(Outcome::Signaled)), "unknown");
    assert_eq!(result_name(&adapter(Outcome::Exited(2))), "fail");
}

#[test]
fn a_gate_whose_control_passes_fails_the_verdict() {
    let repo = fixture("leaky");
    let r = run(&repo, "leaky");
    assert_eq!(result_name(&r.runs[0].result), "pass");
    assert_eq!(names(&r.runs[0].control_results), vec!["pass"]);
    assert_eq!(verdict_name(&r.verdict), "fail");
}

#[test]
fn a_gate_with_a_missing_control_directory_fails_the_verdict() {
    let repo = fixture("missing");
    let r = run(&repo, "missing");
    assert_eq!(result_name(&r.runs[0].result), "pass");
    assert_eq!(names(&r.runs[0].control_results), vec!["unknown"]);
    assert_eq!(verdict_name(&r.verdict), "fail");
}

#[test]
fn passing_gates_whose_controls_all_fail_pass_in_the_order_of_the_plan() {
    let repo = fixture("sound");
    let r = run(&repo, "sound");
    let order: Vec<String> = r.runs.iter().map(|g| String::from_utf8(g.name.clone()).unwrap()).collect();
    let plan: Vec<String> = r.plan.iter().map(|g| String::from_utf8(g.name.clone()).unwrap()).collect();
    assert_eq!(order, plan);
    assert_eq!(order, vec!["also-rejects-bad", "rejects-bad"], "the cheaper gate runs first");
    assert_eq!(names(&r.runs[0].control_results), vec!["fail", "fail"]);
    assert_eq!(names(&r.runs[1].control_results), vec!["fail"]);
    assert_eq!(verdict_name(&r.verdict), "pass");
}

#[test]
fn changing_a_control_reruns_the_controls_and_an_unchanged_one_reuses_the_record() {
    let repo = fixture("freshness");

    let first = run(&repo, "sound");
    assert_eq!(control_runs(&repo), 3, "no record exists, so every control runs");
    assert_eq!(first.controls_rerun, vec!["also-rejects-bad", "rejects-bad"]);

    let second = run(&repo, "sound");
    assert_eq!(control_runs(&repo), 3, "nothing changed, so no control runs");
    assert!(second.controls_rerun.is_empty());
    assert_eq!(names(&second.runs[0].control_results), vec!["fail", "fail"]);
    assert_eq!(verdict_name(&second.verdict), "pass");

    fs::write(repo.join("controls/rejects-bad/has-bad/bad"), "changed").unwrap();
    let third = run(&repo, "sound");
    assert_eq!(control_runs(&repo), 4, "only the control of the changed gate runs again");
    assert_eq!(third.controls_rerun, vec!["rejects-bad"]);
}

#[test]
fn changing_a_gate_file_reruns_its_controls() {
    let repo = fixture("gate-changed");
    run(&repo, "sound");
    assert_eq!(control_runs(&repo), 3);
    let path = repo.join(".pdd/gates/also-rejects-bad.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text + "# a comment changes the hash\n").unwrap();
    let r = run(&repo, "sound");
    assert_eq!(r.controls_rerun, vec!["also-rejects-bad"]);
    assert_eq!(control_runs(&repo), 5);
}

#[test]
fn a_record_that_cannot_be_read_reruns_every_control() {
    let repo = fixture("bad-record");
    run(&repo, "sound");
    fs::write(repo.join("record/controls.json"), "not json").unwrap();
    let r = run(&repo, "sound");
    assert_eq!(r.controls_rerun, vec!["also-rejects-bad", "rejects-bad"]);
    assert_eq!(control_runs(&repo), 6);
}

#[test]
fn a_kind_without_a_plan_from_the_core_is_an_error() {
    let repo = fixture("no-plan");
    let mut all = gates(&repo);
    all.push(all[0].clone());
    let candidate = repo.join("candidate");
    let controls = repo.join("controls");
    let record = repo.join("record/controls.json");
    let places = Places { candidate: &candidate, controls_root: &controls, record: &record, timeout: TIMEOUT };
    assert!(run_kind(&all, "sound", &places).is_err());
    assert_eq!(control_runs(&repo), 0, "no gate runs without a plan");
}
