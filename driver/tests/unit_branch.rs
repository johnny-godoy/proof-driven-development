//! The branch of a unit and the folders of its sessions (driver/src/unit_branch.rs).

use pdd_driver::config::{read_unit, Unit};
use pdd_driver::unit_branch::*;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use Position::*;

const FILES: &[&str] = &[
    ".gitignore",
    "CLAUDE.md",
    "Cargo.toml",
    "core/src/lib.rs",
    "core/src/holders/candidates.toml",
    "core/src/holders/complete.rs",
    "core/src/holders/decide.rs",
    "core/src/holders/mod.rs",
    "core/src/holders/spec.rs",
    "core/src/holders_old/decide.rs",
    "core/src/statements.rs",
    "driver/src/old_holders.rs",
    "mutants/holders/wrong.rs",
    "mutants/ready/other.rs",
    "plan/units/file-holders.toml",
    "reports/how-the-statements-were-written.md",
    "requirements/file-holders.toml",
    "statements/holders/one_holder.rs",
    "statements/ready/other_unit.rs",
];

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    /// A repository with every file of a unit in one commit.
    fn new(name: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("pdd-test-unit-branch-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let repo = Repo(dir);
        repo.git(&["init", "-q"]);
        for path in FILES {
            write(&repo.0, path, &format!("{path}\n"));
        }
        write(&repo.0, ".gitignore", "target/\n");
        write(&repo.0, "core/src/holders/mod.rs", &module_list(&["complete", "decide", "spec"]));
        write(&repo.0, "core/src/statements.rs", &statement_list(&["holders/one_holder", "ready/other_unit"]));
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-qm", "x"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let who = ["-c", "user.name=t", "-c", "user.email=t@invalid"];
        let out = Command::new("git").current_dir(&self.0).args(who).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    fn files(&self, commit: &str) -> BTreeSet<String> {
        self.git(&["ls-tree", "-r", "--name-only", commit]).lines().map(str::to_string).collect()
    }
}

fn module_list(modules: &[&str]) -> String {
    let list: String = modules.iter().map(|m| format!("pub mod {m};\n")).collect();
    format!("use vstd::prelude::*;\n\n{list}\nverus! {{\n}} // verus!\n")
}

fn statement_list(statements: &[&str]) -> String {
    let one = |s: &&str| {
        let name = s.split_once('/').unwrap().1;
        format!("#[path = \"../../statements/{s}.rs\"]\npub mod {name};\npub use {name}::*;\n\n")
    };
    format!("use vstd::prelude::*;\n\n{}verus! {{\n}} // verus!\n", statements.iter().map(one).collect::<String>())
}

fn write(dir: &Path, path: &str, text: &str) {
    fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
    fs::write(dir.join(path), text).unwrap();
}

/// The unit file covers all of `core/` and `mutants/`, so only the rules of the positions hide a file there.
fn unit() -> Unit {
    let text = r#"
        id = "file-holders"
        purpose = "Which operations hold which files."
        requirements = ["requirements/file-holders.toml"]
        directory = "core/src/holders"
        functions = ["holders"]
        inputs = ["Cargo.toml", "core/", "mutants", "statements"]
    "#;
    read_unit(Path::new("file-holders.toml"), text).unwrap()
}

fn listed(dir: &Path) -> BTreeSet<String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<String>) {
        for e in fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(path.strip_prefix(root).unwrap().display().to_string());
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn each_position_finds_only_the_files_that_it_may_read() {
    let repo = Repo::new("sees");
    let never = ["driver/src/old_holders.rs", "reports/how-the-statements-were-written.md"];
    let (code, statement) = ("core/src/holders/decide.rs", "statements/holders/one_holder.rs");
    let mutants = ["mutants/holders/wrong.rs", "core/src/holders/candidates.toml"];
    let proofs = "core/src/holders/complete.rs";
    for (position, hidden) in [
        (SpecWriter, vec![code, proofs, statement, mutants[0], mutants[1]]),
        (StatementWriter, vec![code, proofs, mutants[0], mutants[1]]),
        (RedTeam, vec![code, proofs]),
        (KillWriter, vec![code]),
        (Implementer, mutants.to_vec()),
        (Reviewer, mutants.to_vec()),
    ] {
        let folder = session_folder(&repo.0, &unit(), position, &repo.head()).unwrap();
        let mut expected: BTreeSet<String> = FILES.iter().map(|p| p.to_string()).collect();
        for path in hidden.iter().chain(&never) {
            assert!(expected.remove(*path));
        }
        assert_eq!(listed(folder.path()), expected, "{position:?}");
    }
}

#[test]
fn a_file_that_the_unit_file_does_not_name_is_not_in_the_folder() {
    let repo = Repo::new("inputs");
    let mut unit = unit();
    unit.inputs = vec!["Cargo.toml".into()];
    let folder = session_folder(&repo.0, &unit, Implementer, &repo.head()).unwrap();
    let there = listed(folder.path());
    assert!(!there.contains("core/src/holders_old/decide.rs"));
    assert!(!there.contains("mutants/ready/other.rs"));
    assert!(there.contains("Cargo.toml") && there.contains("core/src/lib.rs"));
}

#[test]
fn a_name_in_the_unit_file_that_does_not_exist_is_an_error() {
    let repo = Repo::new("typo");
    let mut unit = unit();
    unit.requirements = vec!["requirements/file-holder.toml".into()];
    let why = session_folder(&repo.0, &unit, SpecWriter, &repo.head()).err().unwrap();
    assert!(why.contains("requirements/file-holder.toml"), "{why}");
}

#[test]
fn allowed_changes_become_a_commit_that_keeps_every_hidden_file() {
    let repo = Repo::new("take");
    let (unit, start) = (unit(), repo.head());
    let folder = session_folder(&repo.0, &unit, Implementer, &start).unwrap();
    write(folder.path(), "core/src/holders/decide.rs", "new\n");
    write(folder.path(), "core/src/holders/helper.rs", "helper\n");
    write(folder.path(), "core/src/holders/mod.rs", "whatever the session wrote\n");
    write(folder.path(), "core/src/holders/target/x", "ignored by git\n");
    write(folder.path(), ".pdd/brief.json", "of the driver\n");
    let commit = take_changes(&repo.0, &unit, Implementer, &start, &start, folder.path(), "code").unwrap();
    assert_eq!(repo.git(&["rev-parse", &format!("{commit}^")]), start);
    let mut expected = repo.files(&start);
    expected.insert("core/src/holders/helper.rs".into());
    assert_eq!(repo.files(&commit), expected);
    assert_eq!(repo.git(&["show", &format!("{commit}:core/src/holders/decide.rs")]), "new");
    let list = repo.git(&["show", &format!("{commit}:core/src/holders/mod.rs")]);
    assert_eq!(list + "\n", module_list(&["complete", "decide", "helper", "spec"]));
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "the main checkout does not change");

    fs::remove_file(folder.path().join("core/src/holders/decide.rs")).unwrap();
    let commit = take_changes(&repo.0, &unit, Implementer, &start, &start, folder.path(), "code").unwrap();
    assert!(!repo.files(&commit).contains("core/src/holders/decide.rs"));
}

/// The crate builds from the list, so a list that names a hidden or a deleted file stops every session.
#[test]
fn the_two_lists_always_name_the_files_that_are_there() {
    let repo = Repo::new("list");
    let (unit, start) = (unit(), repo.head());
    let list = "core/src/statements.rs";
    let folder = session_folder(&repo.0, &unit, SpecWriter, &start).unwrap();
    assert_eq!(fs::read_to_string(folder.path().join(list)).unwrap(), statement_list(&["ready/other_unit"]));

    let modules = fs::read_to_string(folder.path().join("core/src/holders/mod.rs")).unwrap();
    assert_eq!(modules, module_list(&["spec"]));

    let folder = session_folder(&repo.0, &unit, KillWriter, &start).unwrap();
    fs::remove_file(folder.path().join("statements/holders/one_holder.rs")).unwrap();
    write(folder.path(), "statements/holders/at_most_one.rs", "new\n");
    write(folder.path(), list, "whatever the session wrote\n");
    let commit = take_changes(&repo.0, &unit, KillWriter, &start, &start, folder.path(), "x").unwrap();
    let text = repo.git(&["show", &format!("{commit}:{list}")]);
    assert_eq!(text + "\n", statement_list(&["holders/at_most_one", "ready/other_unit"]));
}

/// The driver and `scripts/check_statements.py --wire` must write the same list, or each would undo the other.
#[test]
fn the_list_of_this_repository_stays_as_the_script_wrote_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let text = std::fs::read_to_string(root.join("core/src/statements.rs")).unwrap();
    let mut names: Vec<String> = Vec::new();
    for line in text.lines().filter_map(|l| l.strip_prefix("#[path = \"../../statements/")) {
        names.push(line.strip_suffix(".rs\"]").unwrap().into());
    }
    assert_eq!(text, statement_list(&names.iter().map(String::as_str).collect::<Vec<_>>()));
}

#[test]
fn a_session_without_a_change_gives_the_same_commit() {
    let repo = Repo::new("same");
    let (unit, start) = (unit(), repo.head());
    for position in Position::ALL {
        let folder = session_folder(&repo.0, &unit, position, &start).unwrap();
        assert_eq!(take_changes(&repo.0, &unit, position, &start, &start, folder.path(), "x"), Ok(start.clone()));
    }
}

#[test]
fn a_change_that_the_position_may_not_make_is_refused() {
    let repo = Repo::new("refused");
    let (unit, start) = (unit(), repo.head());
    for (position, path) in [
        (SpecWriter, "Cargo.toml"),
        (SpecWriter, "core/src/holders/decide.rs"),
        (StatementWriter, "core/src/holders/spec.rs"),
        (StatementWriter, "statements/ready/new.rs"),
        (RedTeam, "statements/holders/one_holder.rs"),
        (RedTeam, "mutants/holders/wrong.rs"),
        (KillWriter, "mutants/holders/wrong.rs"),
        (KillWriter, "core/src/holders/spec.rs"),
        (Implementer, "statements/holders/one_holder.rs"),
        (Implementer, "core/src/holders/spec.rs"),
        (Implementer, "core/src/holders/complete.rs"),
        (Implementer, "core/src/holders_old/decide.rs"),
        (Implementer, "mutants/holders/wrong.rs"),
        (Reviewer, "core/src/holders/decide.rs"),
        (Reviewer, "new.md"),
    ] {
        let folder = session_folder(&repo.0, &unit, position, &start).unwrap();
        write(folder.path(), path, "changed\n");
        match take_changes(&repo.0, &unit, position, &start, &start, folder.path(), "x") {
            Err(NotTaken::Forbidden(why)) => assert!(why.len() == 1 && why[0].starts_with(path), "{why:?}"),
            other => panic!("{position:?} changed {path}: {other:?}"),
        }
    }
}

#[test]
fn a_deleted_or_linked_file_follows_the_same_rule() {
    let repo = Repo::new("deleted");
    let (unit, start) = (unit(), repo.head());
    let folder = session_folder(&repo.0, &unit, Implementer, &start).unwrap();
    let statement = folder.path().join("statements/holders/one_holder.rs");
    fs::remove_file(&statement).unwrap();
    let refused = |r| matches!(r, Err(NotTaken::Forbidden(_)));
    assert!(refused(take_changes(&repo.0, &unit, Implementer, &start, &start, folder.path(), "x")));
    std::os::unix::fs::symlink("../../core/src/holders/decide.rs", &statement).unwrap();
    assert!(refused(take_changes(&repo.0, &unit, Implementer, &start, &start, folder.path(), "x")));
}

#[test]
fn a_git_repository_inside_the_folder_is_refused() {
    let repo = Repo::new("nested");
    let (unit, start) = (unit(), repo.head());
    let folder = session_folder(&repo.0, &unit, Implementer, &start).unwrap();
    let inner = Repo(folder.path().join("core/src/holders/inner"));
    fs::create_dir(&inner.0).unwrap();
    inner.git(&["init", "-q"]);
    inner.git(&["commit", "-q", "--allow-empty", "-m", "x"]);
    match take_changes(&repo.0, &unit, Implementer, &start, &start, folder.path(), "x") {
        Err(NotTaken::Forbidden(why)) => assert!(why[0].contains("repository of its own"), "{why:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_branch_moves_only_from_the_known_commit_and_only_forward() {
    let repo = Repo::new("branch");
    let (unit, start) = (unit(), repo.head());
    make_unit_branch(&repo.0, &unit, &start).unwrap();
    assert!(make_unit_branch(&repo.0, &unit, &start).is_err(), "a branch that exists may hold work");
    let tip = || repo.git(&["rev-parse", &unit_branch(&unit)]);
    let folder = session_folder(&repo.0, &unit, RedTeam, &start).unwrap();
    write(folder.path(), "mutants/holders/new.rs", "m\n");
    let next = take_changes(&repo.0, &unit, RedTeam, &start, &start, folder.path(), "round 1").unwrap();
    assert_eq!(tip(), start, "taking the changes does not move the branch");
    move_unit_branch(&repo.0, &unit, &start, &next).unwrap();
    assert_eq!(tip(), next);
    assert!(move_unit_branch(&repo.0, &unit, &next, &start).is_err(), "back");
    write(folder.path(), "mutants/holders/new.rs", "other\n");
    let other = take_changes(&repo.0, &unit, RedTeam, &start, &start, folder.path(), "again").unwrap();
    assert!(move_unit_branch(&repo.0, &unit, &start, &other).is_err(), "somebody moved the branch");
    assert_eq!(tip(), next);
}

#[test]
fn taking_the_code_out_keeps_the_rest() {
    let repo = Repo::new("code-out");
    let unit = unit();
    write(&repo.0, "core/src/holders/helper.rs", "more code\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-qm", "code"]);
    let after = take_code_out(&repo.0, &unit, &repo.head()).unwrap();
    let mut expected: BTreeSet<String> = FILES.iter().map(|p| p.to_string()).collect();
    expected.remove("core/src/holders/decide.rs");
    assert_eq!(repo.files(&after), expected);
    let list = repo.git(&["show", &format!("{after}:core/src/holders/mod.rs")]);
    assert_eq!(list + "\n", module_list(&["complete", "spec"]));
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_new_unit_gets_its_list_of_files_from_the_driver() {
    let repo = Repo::new("new-unit");
    let mut unit = unit();
    unit.directory = "core/src/fresh".into();
    let folder = session_folder(&repo.0, &unit, SpecWriter, &repo.head()).unwrap();
    write(folder.path(), "core/src/fresh/spec.rs", "spec\n");
    let commit = take_changes(&repo.0, &unit, SpecWriter, &repo.head(), &repo.head(), folder.path(), "x").unwrap();
    assert_eq!(repo.git(&["show", &format!("{commit}:core/src/fresh/mod.rs")]) + "\n", module_list(&["spec"]));
}
