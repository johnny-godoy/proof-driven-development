//! `pdd update` brings newer files into a project, and keeps what the owner changed (proposal 0022, part 2).

use pdd_driver::init::{init, Wanted};
use pdd_driver::template::{files, Ci, Parts};
use pdd_driver::update::{update, update_to, Updated};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const FORMAT: &str = ".github/pull_request_template.md";
const TOOL: &str = ".pdd/tools/lib.py";
const RECORD: &str = ".pdd/files.toml";

fn git(dir: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"];
    let out = Command::new("git").args(who).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", "x"]);
}

/// A project after `pdd init` with every part. Nothing of pdd is in a commit yet.
fn prepared(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pdd-update-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write(&dir, "a.txt", "good\n");
    git(&dir, &["init", "-q"]);
    commit(&dir);
    let wanted = Wanted {
        test: "if test -e broken; then echo it is broken; exit 1; fi".into(),
        broken: b"x".to_vec(),
        broken_path: "broken".into(),
        says: Some("it is broken".into()),
        time_zone: Some("UTC".into()),
        parts: Parts { proofs: true, visible: vec!["pages/".into()], ci: Some(Ci::GitHub) },
    };
    let done = init(&dir, &wanted, Duration::from_secs(20)).unwrap();
    assert!(done.report().1, "{done:?}");
    dir
}

/// The same with everything in a commit.
fn project(test: &str) -> PathBuf {
    let dir = prepared(test);
    commit(&dir);
    dir
}

/// Update to a version whose files are the ones of this program, changed by `change`.
fn to(dir: &Path, version: &str, change: impl Fn(&mut BTreeMap<String, Vec<u8>>)) -> Result<Updated, String> {
    update_to(dir, version, |parts, ci| {
        let mut all: BTreeMap<_, _> = files(parts, ci).into_iter().filter(|(path, _)| path != "trusted.toml").collect();
        all.insert(".pdd/run_tests.sh".into(), fs::read(dir.join(".pdd/run_tests.sh")).unwrap());
        change(&mut all);
        all.into_iter().collect()
    })
}

fn prepend(all: &mut BTreeMap<String, Vec<u8>>, path: &str, text: &str) {
    let file = all.get_mut(path).unwrap();
    *file = [text.as_bytes(), file].concat();
}

#[test]
fn the_changes_of_the_owner_and_of_each_new_version_stay() {
    let dir = project("join");
    let format = read(&dir, FORMAT);
    write(&dir, FORMAT, &format!("{format}\nThe owner's line.\n"));
    write(&dir, ".pdd/ci_setup.sh", "npm ci\n");
    write(&dir, "core/src/lib.rs", "// a unit\n");
    write(&dir, "trusted.toml", "allow = []\n");
    commit(&dir);
    let own = |path: &str| read(&dir, path);

    let two = |all: &mut BTreeMap<String, Vec<u8>>| {
        prepend(all, FORMAT, "Version two.\n");
        prepend(all, TOOL, "# version two\n");
        prepend(all, ".pdd/ci_setup.sh", "# version two\n");
        prepend(all, "core/src/lib.rs", "// version two\n");
        all.insert(".pdd/tools/new.py".into(), b"new\n".to_vec());
        all.remove(".pdd/tools/claims.py");
    };
    let done = to(&dir, "0.2.0", two).unwrap();
    assert_eq!((&done.joined[..], &done.conflicts[..]), (&[FORMAT.to_string()][..], &[][..]), "{done:?}");
    assert_eq!(
        (done.written, done.removed),
        (vec![TOOL.into(), ".pdd/tools/new.py".into()], vec![".pdd/tools/claims.py".to_string()])
    );
    assert_eq!(own(FORMAT), format!("Version two.\n{format}\nThe owner's line.\n"));
    assert!(own(TOOL).starts_with("# version two\n") && own(".pdd/tools/new.py") == "new\n");
    assert!(!dir.join(".pdd/tools/claims.py").exists());
    assert_eq!(
        (own(".pdd/ci_setup.sh"), own("core/src/lib.rs"), own("trusted.toml")),
        ("npm ci\n".into(), "// a unit\n".into(), "allow = []\n".into())
    );
    commit(&dir);

    // The same version again changes nothing.
    let again = to(&dir, "0.2.0", two).unwrap();
    assert!(git(&dir, &["status", "--porcelain"]).is_empty(), "{again:?}");

    // No commit has the text of version two alone, and the next update still knows it. A new clone does too.
    let clone = dir.with_extension("clone");
    let _ = fs::remove_dir_all(&clone);
    git(
        &dir,
        &["clone", "-q", "--no-local", "--depth", "1", &format!("file://{}", dir.display()), clone.to_str().unwrap()],
    );
    let done = to(&clone, "0.10.0", |all| {
        two(all);
        prepend(all, FORMAT, "Version ten.\n");
    })
    .unwrap();
    assert_eq!(done.joined, [FORMAT], "{done:?}");
    assert_eq!(read(&clone, FORMAT), format!("Version ten.\nVersion two.\n{format}\nThe owner's line.\n"));
    assert!(read(&clone, RECORD).contains("version = \"0.10.0\""));

    // When the file is the one of pdd again, nothing is left of the join.
    commit(&clone);
    let alone = read(&clone, FORMAT).replace("\nThe owner's line.\n", "");
    write(&clone, FORMAT, &alone);
    commit(&clone);
    to(&clone, "0.10.0", |all| {
        two(all);
        prepend(all, FORMAT, "Version ten.\n");
    })
    .unwrap();
    assert!(!clone.join(".pdd/originals").exists());
}

#[test]
fn a_clash_is_marked_and_git_takes_the_update_back() {
    let dir = project("clash");
    let format = read(&dir, FORMAT);
    write(&dir, FORMAT, &format!("The owner's title.\n{format}"));
    commit(&dir);
    let done = to(&dir, "0.2.0", |all| {
        prepend(all, FORMAT, "The title of pdd.\n");
        prepend(all, TOOL, "# version two\n");
    })
    .unwrap();
    assert_eq!(
        (&done.conflicts[..], &done.written[..]),
        (&[FORMAT.to_string()][..], &[TOOL.to_string()][..]),
        "{done:?}"
    );
    let (json, ready) = done.report();
    assert!(!ready && json["update"] == "not complete" && json["next"].as_str().unwrap().contains("same place"));
    let now = read(&dir, FORMAT);
    for part in ["<<<<<<< yours\nThe owner's title.\n", "The title of pdd.\n>>>>>>> pdd 0.2.0\n"] {
        assert!(now.contains(part), "{now}");
    }
    git(&dir, &["restore", "."]);
    assert_eq!(read(&dir, FORMAT), format!("The owner's title.\n{format}"));
}

#[test]
fn an_update_starts_only_when_it_can_be_taken_back() {
    let dir = project("refuse");
    let refused = |version: &str| {
        let before = git(&dir, &["status", "--porcelain"]);
        let why = to(&dir, version, |all| prepend(all, TOOL, "# new\n")).unwrap_err();
        assert_eq!(git(&dir, &["status", "--porcelain"]), before);
        why
    };
    assert!(refused("0.0.9").contains("install the newer one"));
    write(&dir, "new.txt", "x");
    assert!(refused("0.2.0").contains("new.txt"));
    fs::remove_file(dir.join("new.txt")).unwrap();
    write(&dir, TOOL, "mine\n");
    assert!(refused("0.2.0").contains("in no commit"));
    git(&dir, &["restore", "."]);
    let record = read(&dir, RECORD);
    write(&dir, RECORD, &record.replace("\".pdd/run_tests.sh\"", "\"../run_tests.sh\""));
    commit(&dir);
    assert!(refused("0.2.0").starts_with(RECORD));
    fs::remove_file(dir.join(RECORD)).unwrap();
    commit(&dir);
    assert!(refused("0.2.0").contains("pdd init first"));
}

#[test]
fn nothing_changes_when_the_old_text_of_a_changed_tool_is_lost() {
    // The owner changes a tool before the first commit, so no commit has the text of pdd.
    let dir = prepared("lost");
    write(&dir, TOOL, &format!("{}# mine\n", read(&dir, TOOL)));
    commit(&dir);
    let new = |all: &mut BTreeMap<String, Vec<u8>>| {
        prepend(all, TOOL, "# version two\n");
        prepend(all, ".pdd/tools/claims.py", "# version two\n");
        prepend(all, ".github/workflows/pdd.yml", "# version two\n");
    };
    let done = to(&dir, "0.2.0", new).unwrap();
    assert!(!done.report().1 && done.not_written.len() == 1 && done.not_written[0].file == TOOL, "{done:?}");
    assert_eq!(done.held_back, [".github/workflows/pdd.yml", ".pdd/tools/claims.py"]);
    assert!(git(&dir, &["status", "--porcelain"]).is_empty());

    // The way out that the report names: join by hand, and save the new text of pdd alone.
    write(&dir, &format!(".pdd/originals/{TOOL}"), &done.not_written[0].content);
    write(&dir, TOOL, &format!("{}# mine\n", done.not_written[0].content));
    commit(&dir);
    let done = to(&dir, "0.2.0", new).unwrap();
    assert!(done.report().1 && done.written.len() == 2, "{done:?}");
    assert!(read(&dir, TOOL).ends_with("# mine\n"));
}

#[test]
fn what_the_owner_removed_or_had_before_stays_so() {
    let dir = project("removed");
    fs::remove_file(dir.join(FORMAT)).unwrap();
    // An own file at the place of a new one, which git ignores, so git could not bring it back.
    write(&dir, ".git/info/exclude", "own.py\n");
    write(&dir, "own.py", "mine\n");
    fs::remove_file(dir.join("rust-toolchain.toml")).unwrap();
    std::os::unix::fs::symlink("a.txt", dir.join("rust-toolchain.toml")).unwrap();
    commit(&dir);
    let done = to(&dir, "0.2.0", |all| {
        prepend(all, FORMAT, "Version two.\n");
        prepend(all, "rust-toolchain.toml", "# version two\n");
        all.insert("own.py".into(), b"pdd\n".to_vec());
    })
    .unwrap();
    let left: Vec<_> = done.left.iter().map(|l| (l.file.as_str(), l.why)).collect();
    assert_eq!(left, [(FORMAT, "you removed it"), ("own.py", "it was there before pdd")]);
    assert_eq!(done.not_written[0].file, "rust-toolchain.toml");
    assert_eq!((read(&dir, "own.py"), read(&dir, "a.txt")), ("mine\n".into(), "good\n".into()));
    assert!(!dir.join(FORMAT).exists());
}

#[test]
fn the_command_says_that_a_new_project_has_the_files_of_this_version() {
    let dir = project("command");
    assert!(update(&dir).unwrap().report().1);
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("update").current_dir(&dir).output().unwrap();
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!((out.status.code(), &json["update"]), (Some(0), &"done".into()), "{json}");
    assert!(
        json["next"].as_str().unwrap().starts_with("nothing changed") && json["left"].as_array().unwrap().is_empty(),
        "{json}"
    );
    assert!(git(&dir, &["status", "--porcelain"]).is_empty());
    fs::remove_file(dir.join("a.txt")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pdd")).arg("update").current_dir(&dir).output().unwrap();
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!((out.status.code(), &json["update"]), (Some(1), &"not done".into()), "{json}");
}
