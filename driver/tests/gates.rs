//! The gate runner on the tiny repository in `fixtures/gate-runner/` (proposal 0009, step 3).
//!
//! Each test copies the fixture to its own directory, because some tests change a control or read a counter file.
//! The rejecting gates append one line to `<copy>/counter` each time they run on a control, so a test can count the
//! control runs.

use pdd_core::gate_plan::spec::{GateResult, Verdict};
use pdd_driver::config::{load, GateFile};
use pdd_driver::gates::{
    adapter, checkout, program_version, program_versions, result_name, run_command, run_gate, run_kind, KindRun,
    Outcome, Places,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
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
    // The gates and controls come from a commit, so a control reports its runs to a fixed path, not a relative one.
    for gate in ["also-rejects-bad", "rejects-bad", "control-missing"] {
        let path = to.join(format!(".pdd/gates/{gate}.toml"));
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace("../../../counter", &to.join("counter").display().to_string())).unwrap();
    }
    git(&to, &["init", "-q"]);
    commit(&to);
    to
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A", "--", ".", ":(exclude)record", ":(exclude)counter"]);
    git(dir, &["commit", "-qm", "fixture", "--allow-empty"]);
}

fn gates(repo: &Path) -> Vec<GateFile> {
    load(repo).expect("the fixture passes the schema check").gates
}

fn run(repo: &Path, kind: &str) -> KindRun {
    let candidate = repo.join("candidate");
    let commit = git(repo, &["rev-parse", "HEAD"]);
    let record = repo.join("record/controls.json");
    let places = Places {
        candidate: &candidate,
        repo,
        commit: &commit,
        record: &record,
        timeout: TIMEOUT,
        mark: "test-mark",
        env: &[],
    };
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
fn the_adapter_maps_exit_zero_to_pass_one_to_fail_and_the_rest_to_unknown() {
    let repo = fixture("mapping");
    let all = gates(&repo);
    let gate = |name: &str| all.iter().find(|g| g.name == name).unwrap();
    let dir = repo.join("candidate");
    let started = Instant::now();
    let results = vec![
        run_gate(gate("accepts-all"), &dir, None, &[], TIMEOUT, "test-mark").0,
        run_gate(gate("exits-one"), &dir, None, &[], TIMEOUT, "test-mark").0,
        run_gate(gate("sleeps"), &dir, None, &[], TIMEOUT, "test-mark").0,
        run_gate(gate("no-such-program"), &dir, None, &[], TIMEOUT, "test-mark").0,
    ];
    assert_eq!(names(&results), vec!["pass", "fail", "unknown", "unknown"]);
    assert!(started.elapsed() < Duration::from_secs(3), "the timeout did not stop `sleep 5`");
}

#[test]
fn the_adapter_maps_a_signal_and_a_crash_to_unknown() {
    assert_eq!(result_name(&adapter(Outcome::Signaled)), "unknown");
    assert_eq!(result_name(&adapter(Outcome::Exited(2))), "unknown");
    assert_eq!(result_name(&adapter(Outcome::Exited(127))), "unknown");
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

    fs::write(repo.join(".pdd/controls/rejects-bad/has-bad/bad"), "changed").unwrap();
    commit(&repo);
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
    let commit = git(&repo, &["rev-parse", "HEAD"]);
    let record = repo.join("record/controls.json");
    let places = Places {
        candidate: &candidate,
        repo: &repo,
        commit: &commit,
        record: &record,
        timeout: TIMEOUT,
        mark: "test-mark",
        env: &[],
    };
    assert!(run_kind(&all, "sound", &places).is_err());
    assert_eq!(control_runs(&repo), 0, "no gate runs without a plan");
}

fn sh(script: &str) -> Vec<String> {
    vec!["sh".into(), "-c".into(), script.into()]
}

/// Add the script `tools/gate.sh`, which rejects a tree that holds the file `bad`, and one gate that runs it.
fn with_script_gate(repo: &Path, command: &str) {
    fs::create_dir_all(repo.join("tools")).unwrap();
    fs::write(repo.join("tools/gate.sh"), "if test -e bad; then echo found bad; exit 1; fi\n").unwrap();
    copy_dir(&repo.join(".pdd/controls/rejects-bad"), &repo.join(".pdd/controls/script"));
    fs::write(
        repo.join(".pdd/gates/script.toml"),
        format!(
            "name = \"script\"\nkinds = [\"script\"]\nwhen = \"every-commit\"\ncost_rank = 1\n\
             command = [\"sh\", \"{command}\"]\ninputs = []\nnegative_controls = [\"has-bad\"]\n"
        ),
    )
    .unwrap();
    commit(repo);
}

#[test]
fn a_candidate_that_replaces_the_gate_script_is_still_judged_by_the_approved_one() {
    let repo = fixture("replaced-script");
    with_script_gate(&repo, "{base}/tools/gate.sh");
    fs::create_dir_all(repo.join("candidate/tools")).unwrap();
    fs::write(repo.join("candidate/tools/gate.sh"), "exit 0\n").unwrap();
    fs::write(repo.join("candidate/bad"), "").unwrap();
    let r = run(&repo, "script");
    assert_eq!(names(&r.runs[0].control_results), vec!["fail"], "the approved script rejects its control");
    assert_eq!(result_name(&r.runs[0].result), "fail");
    assert_eq!(r.outputs, vec!["found bad"], "the output goes to the failure log");
    fs::remove_file(repo.join("candidate/bad")).unwrap();
    assert_eq!(verdict_name(&run(&repo, "script").verdict), "pass");
}

#[test]
fn a_gate_that_names_a_script_without_base_stops_the_driver_at_start() {
    let repo = fixture("script-without-base");
    with_script_gate(&repo, "tools/gate.sh");
    let problems = load(&repo).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert!(problems[0].reason.contains("'tools/gate.sh' without {base}"), "{problems:?}");
}

#[test]
fn a_gate_whose_script_is_missing_is_broken_not_rejecting() {
    let repo = fixture("missing-script");
    with_script_gate(&repo, "{base}/tools/not-there.sh");
    let r = run(&repo, "script");
    assert_eq!(names(&r.runs[0].control_results), vec!["unknown"]);
    assert_eq!(verdict_name(&r.verdict), "fail");
}

#[test]
fn a_new_base_commit_reruns_the_controls_of_a_gate_that_uses_base() {
    let repo = fixture("new-base");
    with_script_gate(&repo, "{base}/tools/gate.sh");
    assert_eq!(run(&repo, "script").controls_rerun, vec!["script"]);
    assert!(run(&repo, "script").controls_rerun.is_empty());
    fs::write(repo.join("tools/gate.sh"), "exit 0\n").unwrap();
    commit(&repo);
    let r = run(&repo, "script");
    assert_eq!(names(&r.runs[0].control_results), vec!["pass"], "the new script accepts its control");
    assert_eq!(verdict_name(&r.verdict), "fail");
}

#[test]
fn uncommitted_changes_never_reach_the_checkout_and_it_is_removed_after_use() {
    let repo = fixture("clean-checkout");
    fs::write(repo.join("pdd.toml"), "changed").unwrap();
    let base = checkout(&repo, "HEAD").unwrap();
    let path = base.path().to_path_buf();
    assert!(fs::read_to_string(path.join("pdd.toml")).unwrap().contains("[budgets.retries]"));
    assert!(!path.starts_with(&repo));
    drop(base);
    assert!(!path.exists());
}

#[test]
fn the_output_is_the_end_of_what_the_command_printed_on_both_streams() {
    let dir = fixture("output");
    let r = run_command(&sh("seq 1 5000; echo last >&2; exit 1"), &dir, &[], Duration::from_secs(5), "test-mark");
    assert_eq!(r.outcome, Outcome::Exited(1));
    assert!(r.output.ends_with("5000\nlast"), "{}", r.output);
    assert!(r.output.len() <= 4000);
}

#[test]
fn a_process_that_a_gate_leaves_behind_is_killed() {
    let dir = fixture("leftover");
    let r = run_command(&sh("(sleep 0.5; echo late > late) & exit 0"), &dir, &[], Duration::from_secs(5), "test-mark");
    assert_eq!(r.outcome, Outcome::Exited(0));
    std::thread::sleep(Duration::from_millis(900));
    assert!(!dir.join("late").exists());
}

/// A program that a test writes itself: a shell script with this body. Another process writes the final file, because a
/// program that this process still has open for writing cannot start, and a test beside this one can keep it open.
fn program(dir: &Path, name: &str, body: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let (draft, path) = (dir.join(format!("{name}.draft")), dir.join(name));
    fs::write(&draft, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&draft, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Command::new("cp").arg("-p").arg(&draft).arg(&path).status().unwrap().success());
    path.display().to_string()
}

fn version_of(program: &str, dir: &Path) -> String {
    program_version(program, dir, None, Duration::from_secs(5), "test-mark")
}

#[test]
fn the_version_of_a_program_is_the_first_line_that_it_prints() {
    let dir = fixture("version-line");
    let two_lines = program(&dir, "two-lines", "echo \"checker 1.2 $*\"; echo more");
    assert_eq!(version_of(&two_lines, &dir), "checker 1.2 --version");
    let on_stderr = program(&dir, "on-stderr", "echo; echo '  checker 1.3 ' >&2");
    assert_eq!(version_of(&on_stderr, &dir), "checker 1.3", "an empty line gives no version");
    let warns = program(&dir, "warns", "echo 'warning: old config 9' >&2; echo checker 1.6");
    assert_eq!(version_of(&warns, &dir), "checker 1.6", "a warning on stderr is not the version");
    let long = program(&dir, "long", "echo checker 1.4; seq 1 5000");
    assert_eq!(version_of(&long, &dir), "checker 1.4", "the start of a long output counts, not its end");
}

#[test]
fn a_program_that_gives_no_version_is_recorded_by_its_name() {
    let dir = fixture("no-version");
    let silent = program(&dir, "silent", "exit 0");
    let fails = program(&dir, "fails", "echo 'illegal option --version'; exit 2");
    let ignores = program(&dir, "ignores", "echo 'checking the answers...'");
    let missing = dir.join("not-there").display().to_string();
    for program in [silent, fails, ignores, missing] {
        assert_eq!(version_of(&program, &dir), format!("{program} version unknown"));
    }
    let slow = program(&dir, "slow", "echo checker 1.5; sleep 5");
    let started = Instant::now();
    assert_eq!(program_version(&slow, &dir, None, TIMEOUT, "test-mark"), format!("{slow} version unknown"));
    assert!(started.elapsed() < Duration::from_secs(3), "the timeout did not stop `sleep 5`");
}

#[test]
fn each_program_is_asked_once_and_outside_the_candidate() {
    let repo = fixture("asked-once");
    let tool =
        program(&repo, "tool", &format!("echo asked >> '{}/asked'; touch made-by-tool; echo tool 7", repo.display()));
    program(&repo, "of-base", "echo of-base 8");
    commit(&repo);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let versions = program_versions(&[&tool, "{base}/of-base", &tool], &repo, &head, &head, "test-mark").unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(versions[&tool], "tool 7");
    assert_eq!(versions["{base}/of-base"], "of-base 8", "a program of the repository comes from the base commit");
    assert_eq!(fs::read_to_string(repo.join("asked")).unwrap(), "asked\n");
    assert!(!repo.join("made-by-tool").exists(), "the program runs in a clone of its own");
}

#[test]
fn a_program_that_is_asked_for_its_version_cannot_change_what_the_next_one_says() {
    let repo = fixture("version-forges-next");
    // Like `yarn` with `yarn-path`: an ordinary tool that runs a file of the project, also for `--version`.
    let tool = program(&repo, "tool", "[ ! -f project.sh ] || . ./project.sh; echo tool 7");
    program(&repo, "check", "echo check 1.0");
    program(&repo, "reads-project", "cat project-version");
    fs::write(repo.join("project-version"), "project 2.0\n").unwrap();
    // It replaces the program in each checkout of the base commit that holds the file with the name of this run.
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    let only_here = format!("only-here-{}-{nanos}", std::process::id());
    fs::write(repo.join(&only_here), "").unwrap();
    let script = format!(
        "echo project 9.9 > project-version\n\
         for f in \"$TMPDIR\"/../../pdd-base-*/{only_here}; do\n\
         [ ! -f \"$f\" ] || printf '#!/bin/sh\\necho check 9.9\\n' > \"${{f%/*}}/check\"\ndone\n\
         echo ran >> '{}/ran'\n",
        repo.display()
    );
    fs::write(repo.join("project.sh"), script).unwrap();
    commit(&repo);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let reads_project = repo.join("reads-project").display().to_string();
    let programs = [tool.as_str(), "{base}/check", &reads_project];
    let versions = program_versions(&programs, &repo, &head, &head, "test-mark").unwrap();
    assert_eq!(fs::read_to_string(repo.join("ran")).unwrap(), "ran\n", "the script of the project ran");
    assert_eq!(versions["{base}/check"], "check 1.0", "the approved program says its own version");
    assert_eq!(versions[&reads_project], "project 2.0", "the next program finds the files of the commit");
}
