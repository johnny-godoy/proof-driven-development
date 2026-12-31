//! `pdd ci`: which gates run on a change, and what counts as passed (proposal 0021, section 3).
//!
//! The gates are shell scripts. Each one writes its name and its unit to a file outside the repository, so a test sees what ran.

use pdd_driver::ci::{as_markdown, check_change, Checked};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Project {
    root: PathBuf,
    repo: PathBuf,
}

const LIB: &str =
    "use vstd::prelude::*;\nverus! {\npub mod statements;\npub mod alpha;\npub mod beta;\npub mod gamma;\n}\n";

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@invalid"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

impl Project {
    /// A project with three units on the branch `main`, on a new branch `change`. The unit `gamma` uses `alpha`.
    fn new(test: &str) -> Project {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ci").join(test);
        let _ = fs::remove_dir_all(&root);
        let p = Project { repo: root.join("repo"), root };
        fs::create_dir_all(&p.repo).unwrap();
        git(&p.repo, &["init", "-q", "-b", "main"]);
        p.write("pdd.toml", "[budgets.retries]\ncode = 1\n");
        // A gate fails when the file `bad` is in its working directory.
        p.write("gate.sh", "[ -e IS_CONTROL ] || echo \"$1${PDD_UNIT:+ $PDD_UNIT}\" >> \"$2\"\n[ ! -e bad ] || { echo the file bad is here; exit 1; }\n");
        p.gate("tests", "code", "[\"docs/\"]");
        for step in ["spec", "kill", "code", "attack"] {
            p.gate(&format!("unit-{step}"), &format!("unit-{step}"), "[\"docs/\", \"NOTES.md\"]");
        }
        p.write("core/src/lib.rs", LIB);
        for unit in ["alpha", "beta", "gamma"] {
            p.unit(unit);
        }
        p.write("core/src/gamma/spec.rs", "use crate::alpha::spec::*;\n");
        p.commit("the project");
        git(&p.repo, &["checkout", "-q", "-b", "change"]);
        p
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.repo.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn gate(&self, name: &str, kind: &str, harmless: &str) {
        let ran = self.root.join("ran");
        self.write(&format!(".pdd/gates/{name}.toml"), &format!(
            "name = \"{name}\"\nkinds = [\"{kind}\"]\nwhen = \"every-commit\"\ncost_rank = 1\ninputs = []\nharmless = {harmless}\n\
             command = [\"sh\", \"{{base}}/gate.sh\", \"{name}\", \"{}\"]\nnegative_controls = [\"bad-file\"]\n", ran.display()));
        self.write(&format!(".pdd/controls/{name}/bad-file/bad"), "x");
        self.write(&format!(".pdd/controls/{name}/bad-file/IS_CONTROL"), "x");
    }

    fn unit(&self, name: &str) {
        self.write(&format!("plan/units/{name}.toml"), &format!(
            "id = \"{name}\"\npurpose = \"p\"\nrequirements = [\"requirements/{name}.toml\"]\ndirectory = \"core/src/{name}\"\nfunctions = [\"f\"]\n"));
        self.write(&format!("core/src/{name}/spec.rs"), "// a spec\n");
        self.write(&format!("core/src/{name}/code.rs"), "// some code\n");
        self.write(&format!("statements/{name}/{name}_is_right.rs"), "// a statement\n");
    }

    fn commit(&self, message: &str) {
        git(&self.repo, &["add", "-A"]);
        git(&self.repo, &["commit", "-q", "--allow-empty", "-m", message]);
    }

    /// Commit, check, and return what ran, sorted, with the result.
    fn check(&self) -> (Vec<String>, Checked) {
        self.commit("a change");
        let _ = fs::remove_file(self.root.join("ran"));
        let checked = check_change(&self.repo, "main").unwrap();
        let mut ran: Vec<String> =
            fs::read_to_string(self.root.join("ran")).unwrap_or_default().lines().map(str::to_string).collect();
        ran.sort();
        (ran, checked)
    }
}

/// The gates of the last check, for each of these units.
fn of(units: &[&str]) -> Vec<String> {
    let mut all: Vec<String> =
        units.iter().flat_map(|u| ["code", "kill", "spec"].map(|s| format!("unit-{s} {u}"))).collect();
    all.sort();
    all
}

fn with_tests(units: &[&str]) -> Vec<String> {
    [vec!["tests".to_string()], of(units)].concat()
}

fn result<'a>(c: &'a Checked, gate: &str, unit: Option<&str>) -> &'a str {
    &c.rows
        .iter()
        .find(|r| r.gate == gate && r.unit.as_deref() == unit)
        .unwrap_or_else(|| panic!("no row {gate}: {c:?}"))
        .result
}

#[test]
fn a_change_of_harmless_files_runs_nothing_and_a_file_on_no_list_runs_everything() {
    let p = Project::new("harmless");
    p.write("docs/guide.md", "x");
    let (ran, checked) = p.check();
    assert!(ran.is_empty() && checked.passed, "{ran:?}");
    assert!(checked.rows.iter().all(|r| r.result == "left out"));
    p.write("NOTES.md", "x");
    assert_eq!(p.check().0, ["tests"], "each gate has its own list");
    p.write("docs-of-another-kind.md", "x");
    assert_eq!(p.check().0, with_tests(&["alpha", "beta", "gamma"]));
}

#[test]
fn only_the_unit_that_changed_and_the_ones_that_use_it_run() {
    let p = Project::new("uses");
    p.write("core/src/beta/code.rs", "// other code\n");
    assert_eq!(p.check().0, with_tests(&["beta"]));
    p.write("requirements/beta.toml", "x");
    assert_eq!(p.check().0, with_tests(&["beta"]));
    p.write("statements/alpha/alpha_is_right.rs", "// another statement\n");
    assert_eq!(p.check().0, with_tests(&["alpha", "beta", "gamma"]), "gamma uses alpha");
}

#[test]
fn a_line_in_a_shared_file_counts_for_its_unit_and_any_other_line_for_all() {
    let p = Project::new("shared");
    p.unit("delta");
    p.write("core/src/lib.rs", &LIB.replace("pub mod gamma;\n", "pub mod gamma;\npub mod delta;\n"));
    assert_eq!(p.check().0, with_tests(&["delta"]));
    p.write("core/src/lib.rs", &LIB.replace("}\n", "pub mod delta;\npub mod nobody_knows_this;\n}\n"));
    assert_eq!(p.check().0, with_tests(&["alpha", "beta", "delta", "gamma"]));
}

#[test]
fn a_new_name_for_an_item_of_a_unit_makes_every_unit_depend_on_it() {
    let p = Project::new("renamed");
    p.write("core/src/lib.rs", &LIB.replace("}\n", "pub use beta::spec::Thing;\n}\n"));
    git(&p.repo, &["checkout", "-q", "main"]);
    p.commit("a second name");
    git(&p.repo, &["checkout", "-q", "-B", "change"]);
    p.write("core/src/beta/spec.rs", "// another spec\n");
    assert_eq!(p.check().0, with_tests(&["alpha", "beta", "gamma"]));
}

#[test]
fn a_change_cannot_loosen_its_own_checks() {
    let p = Project::new("loosen");
    p.gate("tests", "code", "[\"docs/\", \"src/\", \".pdd/\", \"bad\"]");
    p.write("gate.sh", "exit 0\n");
    p.write("src/lib.rs", "x");
    p.write("bad", "x");
    let (ran, checked) = p.check();
    assert_eq!(ran, with_tests(&["alpha", "beta", "gamma"]));
    assert!(!checked.passed && result(&checked, "tests", None) == "fail");
    assert!(checked.notes.iter().any(|n| n.contains("the new ones count after the merge")), "{:?}", checked.notes);
    assert!(as_markdown(&checked).contains("the file bad is here"));
    let careful =
        "Read these files with care, because they decide what counts as checked: .pdd/gates/tests.toml, gate.sh";
    assert!(checked.notes.iter().any(|n| n == careful), "{:?}", checked.notes);
}

#[test]
fn a_change_cannot_take_a_file_off_the_list_of_protected_files_unseen() {
    let p = Project::new("protected");
    git(&p.repo, &["checkout", "-q", "main"]);
    p.write("pdd.toml", "[budgets.retries]\ncode = 1\n[protected]\npaths = [\"docs/law/\", \"law.md\"]\n");
    p.commit("two protected paths");
    git(&p.repo, &["checkout", "-q", "-B", "change"]);
    p.write("docs/lawyers.md", "x");
    assert!(p.check().1.notes.iter().all(|n| !n.contains("with care")));
    p.write("docs/law/loans.md", "x");
    p.write("law.md", "x");
    p.write("pdd.toml", "[budgets.retries]\ncode = 1\n");
    let notes = p.check().1.notes;
    assert!(notes.iter().any(|n| n.ends_with("checked: docs/law/loans.md, law.md, pdd.toml")), "{notes:?}");
}

#[test]
fn a_commit_over_the_limit_needs_a_reason() {
    let p = Project::new("size");
    let lines = |n: usize| "x\n".repeat(n);
    let limit = "[budgets.retries]\ncode = 1\n[commits]\nmost_lines = 10\n";
    p.write("docs/old.md", &(0..50).map(|n| format!("{n}\n")).collect::<String>());
    p.write("docs/a.md", &lines(20));
    // The base has no limit, so nothing is said about commits.
    assert!(p.check().1.rows.iter().all(|r| r.gate != "commit size"));
    git(&p.repo, &["checkout", "-q", "-B", "main"]);
    p.write("pdd.toml", limit);
    p.commit("a limit");
    let change = || git(&p.repo, &["checkout", "-q", "-B", "change", "main"]);

    // Added and removed lines count together: 6 and 5 are too many, 5 and 5 are not. A change cannot raise its own limit.
    for (n, want) in [(6, "fail"), (5, "pass")] {
        change();
        p.write("docs/a.md", &(lines(15) + &"y\n".repeat(n)));
        assert_eq!(result(&p.check().1, "commit size", None), want, "{n}");
    }
    change();
    p.write("docs/b.md", &lines(8));
    p.write("pdd.toml", &limit.replace("10", "1000"));
    p.commit("two files");
    p.write("docs/b.md", &lines(30));
    let checked = p.check().1;
    assert!(!checked.passed);
    let row = checked.rows.iter().find(|r| r.gate == "commit size").unwrap();
    assert!(
        row.output.contains("\"a change\" changes 22 lines, and the most is 10") && row.output.lines().count() == 1,
        "{}",
        row.output
    );

    // What does not count: a lock file, a file of pdd, a moved file, a file that is no text, two small commits, a merge.
    change();
    p.write("web/package-lock.json", &lines(30));
    p.write("Cargo.lock", &lines(30));
    p.write(".pdd/tools/x.py", &lines(30));
    fs::rename(p.repo.join("docs/old.md"), p.repo.join("docs/new.md")).unwrap();
    p.write("docs/picture.png", &format!("\0{}", lines(30)));
    p.commit("nothing to read");
    git(&p.repo, &["checkout", "-q", "-b", "side", "main"]);
    p.write("docs/c.md", &lines(9));
    p.commit("small");
    git(&p.repo, &["checkout", "-q", "change"]);
    p.write("docs/d.md", &lines(9));
    p.commit("small too");
    git(&p.repo, &["merge", "-q", "--no-ff", "-m", "together", "side"]);
    git(&p.repo, &["branch", "-D", "-q", "side"]);
    assert_eq!(result(&p.check().1, "commit size", None), "pass");

    // A reason counts only as a trailer, and the reader sees it.
    for (message, want) in [
        ("big\n\nLarge-Commit: a table of codes", "pass"),
        ("big\n\nLarge-Commit:", "fail"),
        ("Large-Commit: x\n\nbig", "fail"),
    ] {
        change();
        p.write("docs/codes.md", &lines(30));
        p.commit(message);
        let checked = p.check().1;
        assert_eq!(result(&checked, "commit size", None), want, "{message}");
        assert_eq!(
            checked.notes.iter().any(|n| n.contains("changes 30 lines. Its reason: a table of codes")),
            want == "pass"
        );
    }
    // A limit of nothing is an error, and does not switch the check off.
    change();
    p.write("pdd.toml", &limit.replace("10", "0"));
    assert_eq!(result(&p.check().1, "configuration", None), "fail");
    // Nobody can split a commit that pdd makes.
    change();
    p.write("docs/codes.md", &lines(30));
    git(&p.repo, &["add", "-A"]);
    git(&p.repo, &["-c", "user.email=pdd@invalid", "commit", "-q", "-m", "a task"]);
    assert_eq!(result(&p.check().1, "commit size", None), "pass");
}

#[test]
fn a_gate_that_accepts_its_example_of_bad_work_is_broken() {
    let p = Project::new("broken");
    git(&p.repo, &["checkout", "-q", "main"]);
    git(&p.repo, &["rm", "-q", ".pdd/controls/tests/bad-file/bad"]);
    p.commit("the example is good work now");
    git(&p.repo, &["checkout", "-q", "-B", "change"]);
    p.write("src/lib.rs", "x");
    let (_, checked) = p.check();
    assert!(!checked.passed && result(&checked, "tests", None) == "broken");
}

#[test]
fn a_unit_cannot_leave_its_checks_while_its_files_stay() {
    let p = Project::new("leaves");
    git(&p.repo, &["rm", "-q", "plan/units/beta.toml"]);
    let (_, checked) = p.check();
    assert!(!checked.passed && result(&checked, "unit file", Some("beta")) == "fail");
    for place in ["core/src/beta", "statements/beta"] {
        git(&p.repo, &["rm", "-rq", place]);
    }
    p.write("core/src/lib.rs", &LIB.replace("pub mod beta;\n", ""));
    let (ran, checked) = p.check();
    assert_eq!(ran, ["tests"]);
    assert!(checked.passed);
    p.write("plan/units/alpha.toml", "id = 1\n");
    let (_, checked) = p.check();
    assert!(!checked.passed && result(&checked, "plan/units/alpha.toml", None) == "fail");
}

#[test]
fn the_statements_of_a_unit_can_come_before_its_code_and_code_cannot_go_away() {
    let p = Project::new("no-code");
    p.unit("delta");
    fs::remove_file(p.repo.join("core/src/delta/code.rs")).unwrap();
    p.write("core/src/lib.rs", &LIB.replace("pub mod gamma;\n", "pub mod gamma;\npub mod delta;\n"));
    let (ran, checked) = p.check();
    assert_eq!(ran, ["tests", "unit-kill delta", "unit-spec delta"]);
    assert!(checked.passed && result(&checked, "unit-code", Some("delta")) == "left out");
    fs::remove_file(p.repo.join("core/src/beta/code.rs")).unwrap();
    assert!(p.check().0.contains(&"unit-code beta".to_string()));
}

#[test]
fn a_unit_that_nobody_started_is_left_out() {
    let p = Project::new("planned");
    p.unit("delta");
    fs::remove_dir_all(p.repo.join("core/src/delta")).unwrap();
    let (ran, checked) = p.check();
    assert_eq!(ran, ["tests"]);
    assert_eq!(result(&checked, "every gate", Some("delta")), "left out");
}

#[test]
fn a_change_counts_from_where_it_left_the_base() {
    let p = Project::new("fork");
    p.write("docs/guide.md", "x");
    p.commit("a change");
    git(&p.repo, &["checkout", "-q", "main"]);
    p.write("src/lib.rs", "x");
    p.commit("somebody else");
    git(&p.repo, &["checkout", "-q", "change"]);
    assert!(p.check().0.is_empty());
}

#[test]
fn a_base_without_pdd_checks_nothing_and_says_so_and_a_base_without_gates_does_not_pass() {
    let p = Project::new("no-base");
    git(&p.repo, &["checkout", "-q", "main"]);
    git(&p.repo, &["rm", "-rq", ".pdd/gates"]);
    p.commit("no gates");
    git(&p.repo, &["checkout", "-q", "-B", "change"]);
    assert!(check_change(&p.repo, "main").unwrap_err().contains("no gate"));
    git(&p.repo, &["checkout", "-q", "main"]);
    git(&p.repo, &["rm", "-q", "pdd.toml"]);
    p.commit("no pdd");
    git(&p.repo, &["checkout", "-q", "-B", "change"]);
    let checked = check_change(&p.repo, "main").unwrap();
    assert!(checked.passed && checked.notes[0].contains("nothing was checked"));
    assert!(check_change(&p.repo, "nobody").is_err());
}

#[test]
fn the_command_prints_the_table_and_its_exit_code_says_whether_the_change_passes() {
    let p = Project::new("command");
    let run = || {
        let out = Command::new(env!("CARGO_BIN_EXE_pdd")).args(["ci", "--base", "main"]).arg(&p.repo).output().unwrap();
        (String::from_utf8(out.stdout).unwrap(), out.status.code())
    };
    p.write("docs/guide.md", "x");
    p.commit("a change");
    let (said, code) = run();
    assert!(
        code == Some(0) && said.contains("| left out | tests |") && said.ends_with("This change passes.\n"),
        "{said}"
    );
    p.write("bad", "x");
    p.commit("a bad change");
    let (said, code) = run();
    assert!(
        code == Some(1) && said.contains("| fail | tests |") && said.ends_with("This change does not pass.\n"),
        "{said}"
    );
}

#[test]
fn a_gate_of_the_whole_project_gets_the_commit_where_the_change_left_the_base() {
    let p = Project::new("fork-commit");
    git(&p.repo, &["checkout", "-q", "main"]);
    // It fails when the change, as this gate sees it, holds the file of somebody else.
    p.write(
        "gate.sh",
        "[ ! -e bad ] || exit 1\n[ -e IS_CONTROL ] || ! git diff --name-only \"$PDD_STEP_BASE\" HEAD | grep somebody\n",
    );
    p.commit("a gate that looks at the change");
    git(&p.repo, &["checkout", "-q", "-B", "change"]);
    git(&p.repo, &["checkout", "-q", "main"]);
    p.write("src/somebody.rs", "x");
    p.commit("somebody else");
    git(&p.repo, &["checkout", "-q", "change"]);
    p.write("src/lib.rs", "x");
    p.commit("a change");
    let checked = check_change(&p.repo, "main").unwrap();
    assert_eq!(result(&checked, "tests", None), "pass", "{checked:?}");
}
