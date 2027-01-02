//! The records of pdd on the branch `pdd/records` (proposal 0024, part 2). A local repository without a working tree stands in for
//! GitHub, and each clone of it stands in for one computer.

use pdd_driver::operation::{load_record, store_record, OpRecord};
use pdd_driver::receipts::append_record;
use pdd_driver::records_branch::{restore, save, NotDone, Restored, Saved};
use pdd_driver::worker::{create_worktree, remove_worktree};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn git_reads(dir: &Path, args: &[&str], input: &[u8]) -> String {
    let who = ["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"];
    let mut child = Command::new("git")
        .args(who)
        .args(["-c", "commit.gpgSign=false"])
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn git(dir: &Path, args: &[&str]) -> String {
    git_reads(dir, args, b"")
}

fn write(repo: &Path, path: &str, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(repo.join(path).parent().unwrap()).unwrap();
    fs::write(repo.join(path), bytes).unwrap();
}

/// A directory with the remote and the first computer, `a`. The project changes line ends, so a save must not follow it.
fn project(test: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("pdd-records-{}-{test}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let a = dir.join("a");
    write(&a, ".gitignore", "plan/*\n!plan/operations/\n!plan/units/\n!plan/steps.toml\n");
    write(&a, ".gitattributes", "* text=auto eol=crlf\n");
    write(&a, "plan/operations/op1.toml", "id = \"op1\"\n");
    git(&a, &["init", "-q"]);
    git(&a, &["add", "-A"]);
    git(&a, &["commit", "-qm", "fixture"]);
    git(&dir, &["init", "-q", "--bare", "remote"]);
    git(&a, &["remote", "add", "origin", &format!("file://{}", dir.join("remote").display())]);
    git(&a, &["push", "-q", "origin", "main"]);
    (dir, a)
}

fn computer(dir: &Path, name: &str) -> PathBuf {
    git(dir, &["clone", "-q", &format!("file://{}", dir.join("remote").display()), name]);
    dir.join(name)
}

/// The record of an operation that never ran, with bytes that a filter for text would change.
fn op(name: &str) -> String {
    let record =
        json!({ "operation": name, "kind": "k", "state": "Planned", "retries_left": 1, "blocks": 0, "phase": 0 });
    format!("{record}\r\n")
}

/// Records with bytes that a filter for text would change.
fn write_records(repo: &Path) {
    add_to_log(repo, "first");
    let first = String::from_utf8(log_of(repo)).unwrap();
    write(repo, "plan/events.jsonl", first.replace('\n', "\r\n"));
    add_to_log(repo, "second");
    write(repo, "plan/pending.jsonl", b"{\"n\":1}\r\n{\"n\":2}\n\xff\0");
    write(repo, "plan/ops/op1.json", op("op1"));
    write(repo, "plan/answers/op1.json", "{ \"operation\": \"op1\", \"block\": 1, \"text\": \"yes\" }\r\n");
}

/// One more entry at the end of the log. A run only ever adds to it.
fn add_entry(repo: &Path, entry: Value) {
    append_record(&repo.join("plan/events.jsonl"), &entry).unwrap();
}

fn add_to_log(repo: &Path, text: &str) {
    add_entry(repo, json!({ "text": text }));
}

/// The step of `op1` to this state, as the log holds it.
fn step_in_log(repo: &Path, state: &str, phase: impl Into<Value>) {
    let step =
        json!({ "type": "event", "operation": "op1", "outcome": "stepped", "state": state, "phase": phase.into() });
    add_entry(repo, step);
}

fn log_of(repo: &Path) -> Vec<u8> {
    fs::read(repo.join("plan/events.jsonl")).unwrap()
}

/// Delete what git ignores, as `git clean -fdX` does. All records are ignored.
fn delete_ignored(repo: &Path) {
    git(repo, &["clean", "-fdXq"]);
    assert!(!repo.join("plan/events.jsonl").exists());
}

/// One more commit on the local branch `name`, on top of its last one or of `main`. It returns the commit.
fn work_on(repo: &Path, name: &str, text: &str) -> String {
    let full = format!("refs/heads/{name}");
    let old = git(repo, &["for-each-ref", "--format=%(objectname)", &full]);
    let parent = if old.is_empty() { "main".to_string() } else { old };
    let commit = git(repo, &["commit-tree", "main^{tree}", "-p", &parent, "-m", text]);
    git(repo, &["update-ref", &full, &commit]);
    commit
}

/// Every file in `plan/` with its bytes.
fn plan(repo: &Path) -> BTreeMap<String, Vec<u8>> {
    let (mut dirs, mut files) = (vec![repo.join("plan")], BTreeMap::new());
    while let Some(dir) = dirs.pop() {
        for path in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                dirs.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                files.insert(path.strip_prefix(repo).unwrap().display().to_string(), bytes);
            }
        }
    }
    files
}

fn refs(repo: &Path, which: &str) -> String {
    git(repo, &["for-each-ref", "--format=%(refname) %(objectname)", which])
}

fn tip(dir: &Path) -> String {
    refs(&dir.join("remote"), "refs/heads/pdd/records")
}

/// All that a restore could change.
fn state(repo: &Path) -> (BTreeMap<String, Vec<u8>>, String, String) {
    (plan(repo), refs(repo, "refs/heads/"), refs(repo, "refs/pdd/"))
}

#[test]
fn another_computer_gets_the_same_bytes_and_the_same_branches_after_the_first_one_is_gone() {
    let (dir, a) = project("lost");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    work_on(&a, "pdd/unit/u", "two");
    git(&a, &["branch", "pdd/same", "pdd/unit/u"]);
    let (files, branches) = (plan(&a), refs(&a, "refs/heads/pdd/"));
    assert_eq!(save(&a), Ok(Saved::Pushed));
    fs::remove_dir_all(&a).unwrap();
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    let mut restored = plan(&b);
    // The checkout of the project gives this file the line ends of the project.
    assert_eq!(
        restored.insert("plan/operations/op1.toml".into(), "id = \"op1\"\n".into()).unwrap(),
        b"id = \"op1\"\r\n"
    );
    assert_eq!(restored, files);
    assert_eq!(refs(&b, "refs/heads/pdd/"), branches);
    assert_eq!(restore(&b), Ok(Restored::NewestAlready));
    assert_eq!(save(&b), Ok(Saved::NothingNew));
}

#[test]
fn a_computer_with_a_part_of_the_history_saves_and_restores_too() {
    let (dir, a) = project("shallow");
    for n in 0..4 {
        git(&a, &["commit", "-q", "--allow-empty", "-m", &n.to_string()]);
    }
    git(&a, &["push", "-q", "origin", "main"]);
    let url = format!("file://{}", dir.join("remote").display());
    git(&dir, &["clone", "-q", "--depth", "2", &url, "b"]);
    let b = dir.join("b");
    write_records(&b);
    let work = work_on(&b, "pdd/op1/1", "one");
    assert_eq!(save(&b), Ok(Saved::Pushed));
    git(&dir, &["clone", "-q", "--depth", "2", &url, "c"]);
    let c = dir.join("c");
    assert_eq!(restore(&c), Ok(Restored::Restored));
    assert_eq!((plan(&c), git(&c, &["rev-parse", "pdd/op1/1"])), (plan(&b), work));
}

#[test]
fn a_save_holds_only_records_and_continues_the_save_before_it() {
    let (dir, a) = project("parents");
    write_records(&a);
    for not_saved in [
        "plan/lock",
        "plan/handouts/x.json",
        "plan/steps.toml",
        "plan/units/u.toml",
        "plan/ops/op1.json.tmp",
        "plan/notes.md",
    ] {
        write(&a, not_saved, "x");
    }
    let one = work_on(&a, "pdd/op1/1", "one");
    git(&a, &["branch", "pdd/same", &one]);
    assert_eq!(save(&a), Ok(Saved::Pushed));
    let remote = dir.join("remote");
    let names = git(&remote, &["ls-tree", "-r", "--name-only", "pdd/records"]);
    let records = "plan/answers/op1.json\nplan/events.jsonl\nplan/ops/op1.json\nplan/pending.jsonl";
    assert_eq!(names, format!("branches-of-pdd\n{records}"));
    let list = git(&remote, &["cat-file", "blob", "pdd/records:branches-of-pdd"]);
    assert_eq!(list, format!("{one} pdd/op1/1\n{one} pdd/same"));
    assert_eq!(git(&remote, &["rev-parse", "pdd/records^@"]), one, "a commit is a parent once");

    let first = git(&remote, &["rev-parse", "pdd/records"]);
    assert_eq!(save(&a), Ok(Saved::NothingNew));
    assert_eq!(git(&remote, &["rev-parse", "pdd/records"]), first);
    let two = work_on(&a, "pdd/op1/2", "two");
    assert_eq!(save(&a), Ok(Saved::Pushed), "a new branch is a change too");
    assert_eq!(git(&remote, &["rev-parse", "pdd/records^@"]), format!("{first}\n{one}\n{two}"));
}

#[test]
fn a_save_changes_no_index_no_git_setting_and_no_file_in_plan() {
    let (_, a) = project("watched");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    write(&a, "staged.txt", "x");
    git(&a, &["add", "staged.txt"]);
    let before = (fs::read(a.join(".git/index")).unwrap(), fs::read(a.join(".git/config")).unwrap(), plan(&a));
    assert_eq!(save(&a), Ok(Saved::Pushed));
    let after = (fs::read(a.join(".git/index")).unwrap(), fs::read(a.join(".git/config")).unwrap(), plan(&a));
    assert_eq!(before, after);
}

#[test]
fn a_computer_does_not_save_over_the_records_of_another_one() {
    let (dir, a) = project("other");
    write_records(&a);
    assert_eq!(save(&a), Ok(Saved::Pushed));
    let b = computer(&dir, "b");
    // A local copy of the branch makes its commits known to git. That is not the same as having the records.
    git(&b, &["branch", "-q", "pdd/records", "origin/pdd/records"]);
    git(&b, &["branch", "-q", "pdd/looked", "origin/pdd/records"]);
    add_to_log(&b, "other");
    let before = tip(&dir);
    let Err(NotDone::OtherRecords(why)) = save(&b) else { panic!("b saved") };
    assert!(why.contains("another computer saved"), "{why}");
    assert_eq!(tip(&dir), before);
    git(&b, &["branch", "-q", "-D", "pdd/looked"]);
    fs::remove_file(b.join("plan/events.jsonl")).unwrap();
    assert_eq!(restore(&b), Ok(Restored::Restored));
    add_to_log(&b, "b");
    assert_eq!(save(&b), Ok(Saved::Pushed));
    add_to_log(&a, "a");
    assert!(matches!(save(&a), Err(NotDone::OtherRecords(_))));
}

#[test]
fn an_older_computer_gets_the_newer_records_and_no_file_that_went_away() {
    let (dir, a) = project("older");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    let b = computer(&dir, "b");
    restore(&b).unwrap();
    add_to_log(&b, "more");
    fs::remove_file(b.join("plan/answers/op1.json")).unwrap();
    let two = work_on(&b, "pdd/op1/1", "two");
    // Two saves, so the records of `a` are not those of the save just before the last one.
    save(&b).unwrap();
    add_to_log(&b, "even more");
    save(&b).unwrap();
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(log_of(&a), log_of(&b));
    assert!(!a.join("plan/answers/op1.json").exists(), "a run took this answer, so it must not come back");
    assert_eq!(git(&a, &["rev-parse", "pdd/op1/1"]), two);
}

#[test]
fn a_restore_never_overwrites_and_names_what_differs() {
    let (dir, a) = project("conflict");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    let refused = |b: &Path, name: &str| {
        let before = state(b);
        let Err(NotDone::OtherRecords(why)) = restore(b) else { panic!("{name} was overwritten") };
        assert!(why.contains(name), "{why}");
        assert_eq!(state(b), before);
    };
    let b = computer(&dir, "changed");
    write(&b, "plan/ops/op1.json", "mine");
    refused(&b, "plan/ops/op1.json");
    let b = computer(&dir, "extra");
    write(&b, "plan/ops/mine.json", op("mine"));
    refused(&b, "plan/ops/mine.json");
    let b = computer(&dir, "branch");
    work_on(&b, "pdd/op1/1", "mine");
    refused(&b, "pdd/op1/1");
    let b = computer(&dir, "new-branch");
    work_on(&b, "pdd/mine", "mine");
    refused(&b, "pdd/mine");
    let b = computer(&dir, "checked-out");
    git(&b, &["checkout", "-q", "-b", "pdd/op1/1"]);
    refused(&b, "pdd/op1/1");
}

#[test]
fn a_branch_that_was_made_again_from_another_commit_moves_when_the_save_still_has_the_old_one() {
    let (dir, a) = project("made-again");
    write_records(&a);
    let old = work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    let b = computer(&dir, "b");
    restore(&b).unwrap();
    // As the driver does when it starts a session again in the same phase.
    git(&b, &["branch", "-q", "-D", "pdd/op1/1"]);
    let new = work_on(&b, "pdd/op1/1", "again");
    add_to_log(&b, "again");
    assert_eq!(save(&b), Ok(Saved::Pushed));

    // A commit that no save has still stops the restore.
    let mine = work_on(&a, "pdd/op1/1", "mine");
    let before = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("the work of this computer was lost") };
    assert!(why.contains("pdd/op1/1"), "{why}");
    assert_eq!(state(&a), before);
    git(&a, &["update-ref", "refs/heads/pdd/op1/1", &old, &mine]);

    // So does a checkout of the branch, because its files would stay the old ones.
    git(&a, &["worktree", "add", "-q", ".pdd/work/op1-1", "pdd/op1/1"]);
    let before = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("the branch moved under its worktree") };
    assert!(why.contains(".pdd/work/op1-1"), "{why}");
    assert_eq!(state(&a), before);
    git(&a, &["worktree", "remove", "--force", ".pdd/work/op1-1"]);

    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!((git(&a, &["rev-parse", "pdd/op1/1"]), log_of(&a)), (new, log_of(&b)));
    // The old commit is not lost: the save before this one holds it.
    git(&a, &["merge-base", "--is-ancestor", &old, "refs/pdd/records"]);
}

#[test]
fn a_remote_without_the_branch_is_no_error_and_a_remote_that_is_away_is_one() {
    let (dir, a) = project("away");
    assert_eq!(restore(&a), Ok(Restored::NoBranch));
    assert_eq!(save(&a), Ok(Saved::NothingNew), "there is nothing to save yet");
    write_records(&a);
    fs::rename(dir.join("remote"), dir.join("away")).unwrap();
    assert!(matches!(restore(&a), Err(NotDone::Failed(_))));
    assert!(matches!(save(&a), Err(NotDone::Failed(_))));
    fs::rename(dir.join("away"), dir.join("remote")).unwrap();
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn a_push_that_arrived_without_an_answer_is_not_the_save_of_another_computer() {
    let (dir, a) = project("no-answer");
    write_records(&a);
    save(&a).unwrap();
    add_to_log(&a, "more");
    // The remote takes the push and then goes away, before it answers.
    let (remote, away) = (dir.join("remote"), dir.join("away"));
    let hook = remote.join("hooks/post-receive");
    write(
        &remote,
        "hooks/post-receive",
        format!("#!/bin/sh\nmv '{}' '{}'\nkill -9 $PPID\n", remote.display(), away.display()),
    );
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(save(&a), Err(NotDone::Failed(_))));
    fs::remove_file(away.join("hooks/post-receive")).unwrap();
    fs::rename(&away, &remote).unwrap();
    let arrived = tip(&dir);
    assert_eq!(save(&a), Ok(Saved::NothingNew));
    assert_eq!(tip(&dir), arrived);
    add_to_log(&a, "even more");
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn a_restore_that_stopped_halfway_ends_with_the_second_call() {
    let (dir, a) = project("halfway");
    write_records(&a);
    write(&a, "plan/ops/op2.json", op("op2"));
    work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    let b = computer(&dir, "b");
    // An empty directory with the name of a record stops the restore there.
    fs::create_dir_all(b.join("plan/ops/op2.json")).unwrap();
    assert!(matches!(restore(&b), Err(NotDone::Failed(_))));
    assert!(b.join("plan/events.jsonl").exists() && !b.join("plan/pending.jsonl").exists(), "it stopped halfway");
    let before = tip(&dir);
    assert!(save(&b).unwrap_err().to_string().contains("halfway"));
    assert_eq!(tip(&dir), before);
    fs::remove_dir(b.join("plan/ops/op2.json")).unwrap();
    assert_eq!(restore(&b), Ok(Restored::Restored));
    let records =
        |repo: &Path| plan(repo).into_iter().filter(|(p, _)| p != "plan/operations/op1.toml").collect::<Vec<_>>();
    assert_eq!(records(&b), records(&a));
    assert_eq!(save(&b), Ok(Saved::NothingNew));
}

#[test]
fn a_restore_that_stopped_halfway_ends_also_when_the_remote_was_put_back_to_an_older_save() {
    let (dir, a) = project("halfway-older");
    write_records(&a);
    save(&a).unwrap();
    let older = tip(&dir);
    add_to_log(&a, "more");
    work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    let b = computer(&dir, "b");
    fs::create_dir_all(b.join("plan/pending.jsonl")).unwrap();
    assert!(matches!(restore(&b), Err(NotDone::Failed(_))));
    assert_eq!(log_of(&b), log_of(&a), "it stopped halfway");
    fs::remove_dir(b.join("plan/pending.jsonl")).unwrap();
    git(&dir.join("remote"), &["update-ref", "refs/heads/pdd/records", older.rsplit(' ').next().unwrap()]);
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(log_of(&b), log_of(&a));
    assert_eq!(fs::read_to_string(b.join("plan/ops/op1.json")).unwrap(), op("op1"));
    assert_eq!(refs(&b, "refs/heads/pdd/"), refs(&a, "refs/heads/pdd/"));
    assert_eq!(restore(&b), Ok(Restored::NewestAlready));
    add_to_log(&b, "b");
    assert_eq!(save(&b), Ok(Saved::Pushed));
}

/// Add an entry to the log and save, while the remote takes no push. It returns the commit of that save.
fn save_that_fails(dir: &Path, repo: &Path, text: &str) -> String {
    add_to_log(repo, text);
    let hook = dir.join("remote/hooks/pre-receive");
    write(dir, "remote/hooks/pre-receive", "#!/bin/sh\nexit 1\n");
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(save(repo), Err(NotDone::Failed(_))));
    fs::remove_file(hook).unwrap();
    refs(repo, "refs/pdd/records-sent/").lines().last().unwrap().rsplit(' ').next().unwrap().to_string()
}

#[test]
fn records_that_are_only_in_a_save_that_did_not_reach_the_remote_come_back() {
    // How many saves reached the remote before that.
    for saves in [0, 1, 2] {
        let (dir, a) = project(&format!("only-sent-{saves}"));
        write_records(&a);
        for n in 0..saves {
            add_to_log(&a, &format!("saved {n}"));
            save(&a).unwrap();
        }
        // More than ten, and many in the same second: only the newest has all entries.
        for n in 0..12 {
            save_that_fails(&dir, &a, &format!("newest {n}"));
        }
        let (records, before) = (plan(&a), tip(&dir));
        if saves == 2 {
            // The remote is behind the last save too.
            git(&dir.join("remote"), &["update-ref", "refs/heads/pdd/records", "pdd/records^1"]);
        }
        delete_ignored(&a);
        let Err(NotDone::OtherRecords(why)) = save(&a) else { panic!("it saved the loss") };
        assert!(why.contains("Get the saved records back first"), "{why}");

        // It stops halfway first.
        fs::create_dir_all(a.join("plan/pending.jsonl")).unwrap();
        assert!(matches!(restore(&a), Err(NotDone::Failed(_))));
        fs::remove_dir(a.join("plan/pending.jsonl")).unwrap();
        assert_eq!(restore(&a), Ok(Restored::Restored), "{saves}");
        assert_eq!(plan(&a), records);
        // The remote still does not have them, so they can be lost and come back once more.
        delete_ignored(&a);
        assert_eq!(restore(&a), Ok(Restored::Restored), "{saves}");
        assert_eq!(plan(&a), records);

        assert_eq!(save(&a), Ok(Saved::Pushed));
        assert_ne!(tip(&dir), before);
        assert_eq!(refs(&a, "refs/pdd/records-sent/"), "");
        let b = computer(&dir, "b");
        restore(&b).unwrap();
        assert_eq!(log_of(&b), records["plan/events.jsonl"]);
    }
}

#[test]
fn the_newest_records_come_back_also_when_an_older_save_arrived_late() {
    let (dir, a) = project("only-sent-late");
    write_records(&a);
    save(&a).unwrap();
    let older = save_that_fails(&dir, &a, "older");
    save_that_fails(&dir, &a, "newest");
    let records = plan(&a);
    git(&a, &["push", "-q", "origin", &format!("{older}:refs/heads/pdd/records")]);
    // Also when the log is the one of the older save: its last entry is missing.
    let of_older = git_reads(&a, &["cat-file", "--batch"], format!("{older}:plan/events.jsonl\n").as_bytes());
    assert!(of_older.contains("older") && !of_older.contains("newest"));
    let log = String::from_utf8(log_of(&a)).unwrap();
    let last = log.lines().last().unwrap();
    assert!(last.contains("newest"));
    write(&a, "plan/events.jsonl", log.strip_suffix(&format!("{last}\n")).unwrap());
    assert!(matches!(save(&a), Err(NotDone::OtherRecords(_))));
    delete_ignored(&a);
    fs::create_dir_all(a.join("plan/pending.jsonl")).unwrap();
    assert!(matches!(restore(&a), Err(NotDone::Failed(_))));
    fs::remove_dir(a.join("plan/pending.jsonl")).unwrap();
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(plan(&a), records);
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
    assert_eq!(save(&a), Ok(Saved::Pushed));
    assert_eq!(git(&dir.join("remote"), &["rev-parse", "pdd/records^1"]), older);
}

#[test]
fn a_restore_says_when_lost_records_are_only_in_a_save_that_another_computer_did_not_go_on_from() {
    let (dir, a) = project("only-sent-other");
    write_records(&a);
    save(&a).unwrap();
    let b = computer(&dir, "b");
    restore(&b).unwrap();
    let sent = save_that_fails(&dir, &a, "a");
    add_to_log(&b, "b");
    save(&b).unwrap();
    delete_ignored(&a);
    let before = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("nobody was told of the loss") };
    assert!(why.contains(&sent), "{why}");
    assert_eq!(state(&a), before);
    // The way out that the error names.
    let command = why.split("run: ").nth(1).unwrap();
    assert!(Command::new("sh").args(["-c", command]).current_dir(&a).status().unwrap().success());
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(log_of(&a), log_of(&b));

    // The save arrived after all, and another computer went on from it. Then nothing is lost.
    let sent = save_that_fails(&dir, &a, "a again");
    git(&a, &["push", "-q", "origin", &format!("{sent}:refs/heads/pdd/records")]);
    restore(&b).unwrap();
    add_to_log(&b, "b again");
    save(&b).unwrap();
    delete_ignored(&a);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(log_of(&a), log_of(&b));
    assert_eq!(refs(&a, "refs/pdd/records-sent/"), "");
}

#[test]
fn a_computer_that_lost_all_its_records_gets_them_back() {
    let (_, a) = project("deleted");
    write_records(&a);
    save(&a).unwrap();
    let before = plan(&a);
    for path in ["plan/events.jsonl", "plan/pending.jsonl", "plan/ops/op1.json", "plan/answers/op1.json"] {
        fs::remove_file(a.join(path)).unwrap();
    }
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(plan(&a), before);
}

#[test]
fn a_log_that_is_gone_or_that_lost_its_start_is_not_saved_over_the_good_one() {
    let (dir, a) = project("lost-log");
    write_records(&a);
    save(&a).unwrap();
    let (records, before) = (plan(&a), tip(&dir));
    let not_saved = |why_not: &str| {
        let Err(NotDone::OtherRecords(why)) = save(&a) else { panic!("it saved the loss") };
        assert!(why.contains("plan/events.jsonl") && why.contains(why_not), "{why}");
        assert_eq!(tip(&dir), before);
    };

    // Only the log is gone. It comes back, also when the branch on the remote is gone.
    for on_remote in [true, false] {
        fs::remove_file(a.join("plan/events.jsonl")).unwrap();
        not_saved("is gone");
        if !on_remote {
            git(&dir.join("remote"), &["update-ref", "-d", "refs/heads/pdd/records"]);
        }
        assert_eq!(restore(&a), Ok(Restored::Restored));
        assert_eq!(plan(&a), records);
        git(&dir.join("remote"), &["update-ref", "refs/heads/pdd/records", before.rsplit(' ').next().unwrap()]);
    }

    // All records are gone, and the next run began a new log.
    delete_ignored(&a);
    add_to_log(&a, "new");
    not_saved("does not go on");
    let now = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("the new log was not seen") };
    assert!(why.contains("plan/events.jsonl"), "{why}");
    assert_eq!(state(&a), now);
    // The way out that the error of `save` names.
    fs::rename(a.join("plan/events.jsonl"), dir.join("new-log")).unwrap();
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(plan(&a), records);

    // The last line of this log has no end, so it is no entry. A person removes it, and the log goes on from there.
    let good = log_of(&a);
    write(&a, "plan/events.jsonl", [&good[..], b"{\"content\":{\xff"].concat());
    assert_eq!(save(&a), Ok(Saved::Pushed));
    write(&a, "plan/events.jsonl", good);
    add_to_log(&a, "third");
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn a_record_that_the_driver_never_deletes_is_not_saved_as_gone_and_comes_back() {
    let (dir, a) = project("lost-one");
    write_records(&a);
    save(&a).unwrap();
    let (records, before) = (plan(&a), tip(&dir));
    for path in ["plan/ops/op1.json", "plan/pending.jsonl"] {
        fs::remove_file(a.join(path)).unwrap();
        let Err(NotDone::OtherRecords(why)) = save(&a) else { panic!("it saved the loss of {path}") };
        assert!(why.contains(path) && why.contains("is gone"), "{why}");
        assert_eq!(tip(&dir), before);
        assert_eq!(restore(&a), Ok(Restored::Restored), "{path}");
        assert_eq!(plan(&a), records);
    }

    // The log went on after the loss. No call takes the new entries away, and the error names the way out.
    fs::remove_dir_all(a.join("plan/ops")).unwrap();
    add_to_log(&a, "more");
    assert!(matches!(save(&a), Err(NotDone::OtherRecords(_))));
    let now = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("the new entry was not seen") };
    assert!(why.contains("plan/events.jsonl") && why.contains("move this file out of plan/"), "{why}");
    assert_eq!(state(&a), now);
    fs::rename(a.join("plan/events.jsonl"), dir.join("longer-log")).unwrap();
    assert_eq!(restore(&a), Ok(Restored::Restored));
    fs::rename(dir.join("longer-log"), a.join("plan/events.jsonl")).unwrap();
    assert_eq!(save(&a), Ok(Saved::Pushed));

    // The driver deletes an answer itself, so that is no loss.
    fs::remove_file(a.join("plan/answers/op1.json")).unwrap();
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn the_results_of_the_controls_of_the_gates_stay_on_their_computer() {
    let (dir, a) = project("controls");
    write_records(&a);
    write(&a, "plan/controls.json", "of a");
    save(&a).unwrap();
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert!(!b.join("plan/controls.json").exists(), "this computer did not run the controls");
    // Other results stop no restore and no save, and nothing changes them.
    write(&b, "plan/controls.json", "of b");
    assert_eq!(save(&b), Ok(Saved::NothingNew));
    add_to_log(&a, "more");
    save(&a).unwrap();
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(fs::read(b.join("plan/controls.json")).unwrap(), b"of b");
    assert_eq!(fs::read(a.join("plan/controls.json")).unwrap(), b"of a");
}

/// The record of `op1` in the phase `phase`, while its session runs. `mark` is the name of the processes of that session.
fn running(phase: usize, mark: Option<&str>) -> OpRecord {
    let record = json!({
        "operation": "op1", "kind": "k", "state": "Running", "retries_left": 1, "blocks": 0, "phase": phase, "running": mark,
    });
    serde_json::from_value(record).unwrap()
}

fn write_running(repo: &Path, phase: usize) {
    step_in_log(repo, "Running", phase);
    store_record(repo, &running(phase, Some(&format!("pdd-op1-{phase}-1")))).unwrap();
}

/// What a restore writes for that record.
fn without_mark(phase: usize) -> String {
    serde_json::to_string_pretty(&running(phase, None)).unwrap() + "\n"
}

#[test]
fn a_restore_does_not_take_over_the_name_of_a_process_of_another_computer() {
    let (dir, a) = project("running");
    write_records(&a);
    write_running(&a, 1);
    save(&a).unwrap();
    let of_a = plan(&a);
    let (b, c) = (computer(&dir, "b"), computer(&dir, "c"));
    // The first restore on `c` stops after it wrote the record.
    fs::create_dir_all(c.join("plan/pending.jsonl")).unwrap();
    assert!(matches!(restore(&c), Err(NotDone::Failed(_))));
    fs::remove_dir(c.join("plan/pending.jsonl")).unwrap();
    for other in [&b, &c] {
        assert_eq!(restore(other), Ok(Restored::Restored));
        assert_eq!(restore(other), Ok(Restored::NewestAlready));
        assert_eq!(load_record(other, "op1").unwrap().unwrap(), running(1, None));
    }
    // The computer that saved it keeps the name, because the process can still be there.
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
    assert_eq!(plan(&a), of_a);

    // The record without the name is no record of `b` alone, so newer ones replace it, also when they are two saves ahead.
    for phase in [2, 3] {
        add_to_log(&a, "more");
        write_running(&a, phase);
        save(&a).unwrap();
    }
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(load_record(&b, "op1").unwrap().unwrap(), running(3, None));
    // But one that says something else stays.
    store_record(&c, &running(7, None)).unwrap();
    let before = state(&c);
    let Err(NotDone::OtherRecords(why)) = restore(&c) else { panic!("it was overwritten") };
    assert!(why.contains("plan/ops/op1.json"), "{why}");
    assert_eq!(state(&c), before);
}

#[test]
fn a_restore_that_stopped_halfway_says_how_to_give_it_up_when_the_remote_has_other_records() {
    let (dir, a) = project("halfway-other");
    write_records(&a);
    write_running(&a, 1);
    // A shell would run a part of this name.
    for name in ["pdd/op1/1", "pdd/x$(touch${IFS}bad)'&&true"] {
        work_on(&a, name, name);
    }
    save(&a).unwrap();
    let half = git(&a, &["rev-parse", "refs/pdd/records"]);
    let b = computer(&dir, "b");
    fs::create_dir_all(b.join("plan/pending.jsonl")).unwrap();
    assert!(matches!(restore(&b), Err(NotDone::Failed(_))));
    fs::remove_dir(b.join("plan/pending.jsonl")).unwrap();
    git(&dir.join("remote"), &["update-ref", "-d", "refs/heads/pdd/records"]);
    let c = computer(&dir, "c");
    add_to_log(&c, "c");
    write(&c, "plan/pending.jsonl", "");
    save(&c).unwrap();

    let before = state(&b);
    assert!(save(&b).unwrap_err().to_string().contains("halfway"));
    let Err(NotDone::OtherRecords(why)) = restore(&b) else { panic!("it mixed the records of two computers") };
    let files = "plan/answers/op1.json, plan/events.jsonl, plan/ops/op1.json. Then";
    assert!(why.contains(&half) && why.contains(files), "{why}");
    assert_eq!(state(&b), before);
    // The way out that the error names.
    for path in ["plan/answers/op1.json", "plan/events.jsonl", "plan/ops/op1.json"] {
        fs::rename(b.join(path), dir.join(path.replace('/', "-"))).unwrap();
    }
    let command = why.split("run: ").nth(1).unwrap();
    assert!(Command::new("sh").args(["-c", command]).current_dir(&b).status().unwrap().success());
    assert!(!b.join("bad").exists());
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!((log_of(&b), refs(&b, "refs/heads/pdd/")), (log_of(&c), String::new()));
    add_to_log(&b, "b");
    assert_eq!(save(&b), Ok(Saved::Pushed));
}

#[test]
fn a_restore_that_stopped_halfway_ends_when_another_computer_went_on_from_that_save() {
    let (dir, a) = project("halfway-newer");
    write_records(&a);
    save(&a).unwrap();
    let b = computer(&dir, "b");
    fs::create_dir_all(b.join("plan/pending.jsonl")).unwrap();
    assert!(matches!(restore(&b), Err(NotDone::Failed(_))));
    fs::remove_dir(b.join("plan/pending.jsonl")).unwrap();
    for n in 0..3 {
        add_to_log(&a, &n.to_string());
        save(&a).unwrap();
    }
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(log_of(&b), log_of(&a));
}

#[test]
fn a_file_that_is_no_record_of_an_operation_is_not_saved_as_one() {
    let (dir, a) = project("no-record");
    write_records(&a);
    write(&a, "plan/ops/op2.json", op("op1"));
    let why = save(&a).unwrap_err().to_string();
    assert!(why.contains("plan/ops/op2.json"), "{why}");
    assert_eq!(tip(&dir), "", "no computer could get this save back");
}

#[test]
fn a_branch_that_is_gone_comes_back_and_newer_work_on_this_computer_stays() {
    let (dir, a) = project("branch-gone");
    write_records(&a);
    let one = work_on(&a, "pdd/op1/1", "one");
    work_on(&a, "pdd/op2/1", "two");
    save(&a).unwrap();
    let branches = refs(&a, "refs/heads/pdd/");
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(refs(&a, "refs/heads/pdd/"), branches);
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
    assert_eq!(save(&a), Ok(Saved::NothingNew));

    // With newer records and newer work on another branch, only the branch comes back.
    add_to_log(&a, "newer");
    work_on(&a, "pdd/op2/1", "newer");
    let before = state(&a);
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(state(&a), before);
    assert_eq!(save(&a), Ok(Saved::Pushed));
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(git(&b, &["rev-parse", "pdd/op1/1"]), one);

    // The driver deletes a branch itself, so a save without it is fine.
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    assert_eq!(save(&a), Ok(Saved::Pushed));
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
    // On the other computer it goes away too, because an earlier save has it. One that no save ever had stays, and so does one that
    // is checked out.
    git(&b, &["branch", "-q", "pdd/mine", &one]);
    git(&b, &["worktree", "add", "-q", ".pdd/work/op1-1", "pdd/op1/1"]);
    assert_eq!(restore(&b), Ok(Restored::NewestAlready));
    assert_eq!(git(&b, &["rev-parse", "pdd/op1/1"]), one);
    git(&b, &["worktree", "remove", ".pdd/work/op1-1"]);
    add_to_log(&a, "after that");
    save(&a).unwrap();
    assert_eq!(restore(&b), Ok(Restored::Restored));
    let without_mine = refs(&b, "refs/heads/pdd/").replace(&format!("refs/heads/pdd/mine {one}\n"), "");
    assert_eq!(without_mine, refs(&a, "refs/heads/pdd/"));
    assert_eq!(git(&b, &["rev-parse", "pdd/mine"]), one);
    git(&b, &["merge-base", "--is-ancestor", &one, "refs/pdd/records"]);
}

/// The record of `op1` in the phase `phase`. Without a base, its next session starts from the base branch.
fn write_op1(repo: &Path, phase: u32, base: Option<&str>, unit: Option<&str>) {
    let record = json!({
        "operation": "op1", "kind": "k", "state": "Running", "retries_left": 1, "blocks": 0, "phase": phase, "base": base,
        "unit": unit,
    });
    step_in_log(repo, "Running", phase);
    write(repo, "plan/ops/op1.json", record.to_string());
}

#[test]
fn a_branch_that_the_driver_deleted_to_start_again_stays_away_on_every_computer() {
    let (dir, a) = project("start-again");
    write_records(&a);
    let main = git(&a, &["rev-parse", "main"]);
    work_on(&a, "pdd/op1/1", "earlier phase");
    create_worktree(&a, "op1", 2, "main").unwrap();
    write_op1(&a, 2, Some(&main), None);
    save(&a).unwrap();
    let (b, c) = (computer(&dir, "b"), computer(&dir, "c"));
    for other in [&b, &c] {
        assert_eq!(restore(other), Ok(Restored::Restored));
    }
    let branches = refs(&a, "refs/heads/pdd/");

    // What `start_again` of the driver does.
    remove_worktree(&a, "op1", 2).unwrap();
    add_to_log(&a, "start again");
    write_op1(&a, 2, None, None);
    let now = state(&a);
    assert_eq!(restore(&a), Ok(Restored::NewestAlready), "no save came after the deletion");
    assert_eq!(state(&a), now);
    // The branch of the earlier phase is not deleted on purpose, so it comes back when it is lost.
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(state(&a), now);
    create_worktree(&a, "op1", 2, "main").unwrap();
    remove_worktree(&a, "op1", 2).unwrap();
    save(&a).unwrap();

    // A worktree can hold work, so it stays, and the error says what to do.
    git(&b, &["worktree", "add", "-q", ".pdd/work/op1-2", "pdd/op1/2"]);
    let before = state(&b);
    let Err(NotDone::OtherRecords(why)) = restore(&b) else { panic!("the task of b cannot start") };
    assert!(why.contains("pdd/op1/2") && why.contains(".pdd/work/op1-2"), "{why}");
    assert_eq!(state(&b), before);
    // Git still knows the worktree when only its folder is deleted.
    fs::remove_dir_all(b.join(".pdd/work/op1-2")).unwrap();
    for other in [&b, &c] {
        assert_eq!(restore(other), Ok(Restored::Restored));
        assert_eq!(refs(other, "refs/heads/pdd/"), refs(&a, "refs/heads/pdd/"));
        create_worktree(other, "op1", 2, "main").unwrap();
    }
    assert_eq!(refs(&b, "refs/heads/pdd/"), branches);

    // A save while a session starts can hold the record from before and the new branch.
    create_worktree(&a, "op1", 2, "main").unwrap();
    add_to_log(&a, "starts");
    save(&a).unwrap();
    let d = computer(&dir, "d");
    assert_eq!(restore(&d), Ok(Restored::Restored));
    assert_eq!(restore(&d), Ok(Restored::NewestAlready));
    create_worktree(&d, "op1", 2, "main").unwrap();
}

#[test]
fn a_lost_branch_of_a_step_of_a_unit_comes_back_also_when_its_record_has_no_base() {
    let (_, a) = project("step-branch");
    write_records(&a);
    write_op1(&a, 1, None, Some("u"));
    let one = work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(git(&a, &["rev-parse", "pdd/op1/1"]), one);
}

#[test]
fn an_old_name_of_a_branch_of_the_remote_in_a_clone_does_not_stop_a_restore() {
    let (dir, a) = project("old-tracking");
    write_records(&a);
    for n in 0..3 {
        git(&a, &["commit", "-q", "--allow-empty", "-m", &n.to_string()]);
    }
    git(&a, &["push", "-q", "origin", "main", "main:refs/heads/pdd/records/1"]);
    let b = computer(&dir, "b");
    let url = format!("file://{}", dir.join("remote").display());
    git(&dir, &["clone", "-q", "--depth", "1", "--no-single-branch", &url, "shallow"]);
    let c = dir.join("shallow");
    assert!(matches!(save(&a), Err(NotDone::Failed(_))));
    git(&dir.join("remote"), &["update-ref", "-d", "refs/heads/pdd/records/1"]);
    for n in 0..3 {
        add_to_log(&a, &n.to_string());
        save(&a).unwrap();
    }
    // This clone has only the end of the saves, so a second fetch gets the others.
    git(&c, &["fetch", "-q", "--depth", "1", "--refmap=", "origin", "pdd/records"]);
    for clone in [&b, &c] {
        let old = refs(clone, "refs/remotes/");
        assert!(old.contains("refs/remotes/origin/pdd/records/1"), "{old}");
        assert_eq!(restore(clone), Ok(Restored::Restored));
        assert_eq!(log_of(clone), log_of(&a));
        assert_eq!(refs(clone, "refs/remotes/"), old);
    }
}

#[test]
fn a_branch_that_only_a_save_of_this_computer_has_is_not_lost() {
    // Whether an earlier save reached the remote.
    for saved_before in [false, true] {
        let (dir, a) = project(&format!("branch-only-sent-{saved_before}"));
        write_records(&a);
        if saved_before {
            save(&a).unwrap();
        }
        let one = work_on(&a, "pdd/op1/1", "one");
        save_that_fails(&dir, &a, "newest");
        git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
        assert_eq!(restore(&a), Ok(Restored::Restored), "{saved_before}");
        assert_eq!(git(&a, &["rev-parse", "pdd/op1/1"]), one);
        assert_eq!(save(&a), Ok(Saved::Pushed));
    }

    // The save reached the remote, and then somebody deleted the branch there and another computer saved the same records.
    let (dir, a) = project("branch-other-history");
    write_records(&a);
    let one = work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    git(&dir.join("remote"), &["update-ref", "-d", "refs/heads/pdd/records"]);
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    assert_eq!(restore(&a), Ok(Restored::Restored), "the remote has nothing, but this computer has its save");
    git(&a, &["branch", "-q", "-D", "pdd/op1/1"]);
    let b = computer(&dir, "b");
    write_records(&b);
    save(&b).unwrap();
    let before = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("the branch was lost without a word") };
    let own = git(&a, &["rev-parse", "refs/pdd/records"]);
    assert!(why.contains(&own) && why.contains("git update-ref -d refs/pdd/records"), "{why}");
    assert_eq!(state(&a), before);
    git(&a, &["merge-base", "--is-ancestor", &one, &own]);
    git(&a, &["update-ref", "-d", "refs/pdd/records"]);
    assert_eq!(restore(&a), Ok(Restored::NewestAlready));
}

#[test]
fn a_save_names_the_branch_on_the_remote_that_leaves_no_place_for_the_records() {
    let (dir, a) = project("in-the-way");
    write_records(&a);
    let remote = dir.join("remote");
    // Not in the way, also when the name looks like it.
    git(&a, &["push", "-q", "origin", "main:refs/heads/pdd/records-of-mine", "main:refs/heads/x/pdd/records/1"]);
    for name in ["pdd/records/1", "pdd/records/deep/er"] {
        git(&a, &["push", "-q", "origin", &format!("main:refs/heads/{name}")]);
        let Err(NotDone::Failed(why)) = save(&a) else { panic!("{name} is not in the way") };
        assert!(why.contains(&format!("the remote has the branch {name},")), "{why}");
        assert!(!why.contains("cannot lock ref"), "{why}");
        git(&remote, &["update-ref", "-d", &format!("refs/heads/{name}")]);
    }
    // Another reason for a failed push stays as git gives it.
    save_that_fails(&dir, &a, "more");
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn a_restore_says_when_lost_records_are_only_in_the_last_save_and_the_remote_does_not_go_on_from_it() {
    let (dir, a) = project("only-last");
    write_records(&a);
    save(&a).unwrap();
    let last = git(&a, &["rev-parse", "refs/pdd/records"]);
    git(&dir.join("remote"), &["update-ref", "-d", "refs/heads/pdd/records"]);
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::NoBranch));
    add_to_log(&b, "b");
    assert_eq!(save(&b), Ok(Saved::Pushed));

    delete_ignored(&a);
    assert!(matches!(save(&a), Err(NotDone::OtherRecords(_))));
    let before = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("nobody was told of the loss") };
    assert!(why.contains(&last), "{why}");
    assert_eq!(state(&a), before);
    // The way out that the error names.
    let command = why.split("run: ").nth(1).unwrap();
    assert!(Command::new("sh").args(["-c", command]).current_dir(&a).status().unwrap().success());
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(log_of(&a), log_of(&b));

    // Another computer went on from the last save. Then nothing is lost.
    add_to_log(&b, "b again");
    save(&b).unwrap();
    delete_ignored(&a);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(log_of(&a), log_of(&b));
}

#[test]
fn a_shallow_clone_that_has_only_the_end_of_the_saves_restores_them() {
    let (dir, a) = project("cut-off");
    for n in 0..4 {
        git(&a, &["commit", "-q", "--allow-empty", "-m", &n.to_string()]);
    }
    git(&a, &["push", "-q", "origin", "main"]);
    write_records(&a);
    let mut logs = vec![];
    for n in 0..4 {
        work_on(&a, "pdd/op1/1", &n.to_string());
        add_to_log(&a, &n.to_string());
        save(&a).unwrap();
        logs.push(log_of(&a));
    }
    write(&a, "plan/operations/op1.toml", "id = \"op1\"\r\n");
    let url = format!("file://{}", dir.join("remote").display());
    let check = |b: &Path, name: &str| {
        // The log of the first save, which the clone does not have.
        write(b, "plan/events.jsonl", &logs[0]);
        assert_eq!(restore(b), Ok(Restored::Restored), "{name}");
        assert_eq!(plan(b), plan(&a), "{name}");
        assert_eq!(refs(b, "refs/heads/pdd/"), refs(&a, "refs/heads/pdd/"), "{name}");
        assert_eq!(restore(b), Ok(Restored::NewestAlready), "{name}");
    };
    for depth in ["1", "2", "3"] {
        let name = format!("all-{depth}");
        git(&dir, &["clone", "-q", "--depth", depth, "--no-single-branch", &url, &name]);
        check(&dir.join(&name), &name);
    }
    let fetched = |name: &str| {
        git(&dir, &["clone", "-q", "--depth", "1", &url, name]);
        git(&dir.join(name), &["fetch", "-q", "--depth", "1", "origin", "pdd/records"]);
        dir.join(name)
    };
    check(&fetched("fetched"), "fetched");
    // The clone has the end of the saves from before the last one.
    let b = fetched("before-the-last");
    add_to_log(&a, "last");
    save(&a).unwrap();
    check(&b, "before-the-last");
    add_to_log(&b, "b");
    assert_eq!(save(&b), Ok(Saved::Pushed));
}

#[test]
fn a_save_that_arrives_late_is_not_the_save_of_another_computer() {
    let (dir, a) = project("late");
    let remote = dir.join("remote");
    let hook = |text: &str| {
        write(&remote, "hooks/pre-receive", format!("#!/bin/sh\n{text}\n"));
        fs::set_permissions(remote.join("hooks/pre-receive"), fs::Permissions::from_mode(0o755)).unwrap();
    };
    let sent = || -> Vec<String> {
        refs(&a, "refs/pdd/records-sent/").lines().map(|l| l.rsplit(' ').next().unwrap().to_string()).collect()
    };
    let fails = |text: &str| {
        let before = sent();
        add_to_log(&a, text);
        hook("exit 1");
        assert!(matches!(save(&a), Err(NotDone::Failed(_))));
        fs::remove_file(remote.join("hooks/pre-receive")).unwrap();
        let new = sent().into_iter().find(|s| !before.contains(s)).unwrap();
        // The remote has the commit now, and its branch moves later.
        git(&a, &["push", "-q", "origin", &format!("{new}:refs/late/{new}")]);
        new
    };
    let parent = || git(&remote, &["rev-parse", "pdd/records^1"]);
    write_records(&a);
    save(&a).unwrap();

    // The first one arrives while the next save goes out.
    let first = fails("one");
    add_to_log(&a, "two");
    hook(&format!("env -u GIT_QUARANTINE_PATH git update-ref refs/heads/pdd/records {first}"));
    // Only once: the hook takes itself away.
    let text = fs::read_to_string(remote.join("hooks/pre-receive")).unwrap();
    hook(&format!("rm '{}'\n{}", remote.join("hooks/pre-receive").display(), text.lines().last().unwrap()));
    assert_eq!(save(&a), Ok(Saved::Pushed));
    assert_eq!((parent(), sent()), (first, vec![]));

    // Two were sent, and the older one arrives. That is no reason to restore something, and the next save goes on from it.
    for restore_first in [true, false] {
        let (older, newer) = (fails("three"), fails("four"));
        assert_eq!(sent().len(), 2);
        assert!(older != newer);
        git(&remote, &["update-ref", "refs/heads/pdd/records", &older]);
        if restore_first {
            assert_eq!(restore(&a), Ok(Restored::NewestAlready));
        }
        assert_eq!(save(&a), Ok(Saved::Pushed));
        assert_eq!((parent(), sent()), (older, vec![]));
    }
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(log_of(&b), log_of(&a));
}

/// Whether the test `name` goes on here. Its stand-in for ssh is in the settings of the repository. These variables of the
/// developer would come first, and settings such as `ssh.variant` would change what git does with it. So the test runs once more in
/// a process without them, and only that one goes on.
fn runs_without_ssh_settings(name: &str) -> bool {
    const CHILD: &str = "PDD_TEST_WITHOUT_SSH_SETTINGS";
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let mut child = Command::new(std::env::current_exe().unwrap());
    for variable in ["GIT_SSH_COMMAND", "GIT_SSH", "GIT_SSH_VARIANT"] {
        child.env_remove(variable);
    }
    child.env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
    let out = child.args(["--exact", name, "--nocapture"]).env(CHILD, "1").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    // A wrong name would run no test, and that is no error for the test program.
    assert!(out.status.success() && text.contains("1 passed"), "{text}{}", String::from_utf8_lossy(&out.stderr));
    false
}

/// A program in the place of ssh. It writes down its arguments and runs the command for the other computer on this one.
/// `first` runs before that.
fn stand_in_for_ssh(dir: &Path, name: &str, first: &str) -> (PathBuf, PathBuf) {
    let (program, log) = (dir.join("bin").join(name), dir.join(format!("{name}.log")));
    let text = format!(
        "#!/bin/sh\n{first}\necho \"$*\" >> '{}'\nfor last; do :; done\ncase \" $* \" in *' -G '*) exit 0;; esac\neval \"$last\"\n",
        log.display()
    );
    write(dir, &format!("bin/{name}"), text);
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    (program, log)
}

#[test]
fn over_ssh_the_command_of_the_user_runs_and_is_told_not_to_ask_and_to_end() {
    if !runs_without_ssh_settings("over_ssh_the_command_of_the_user_runs_and_is_told_not_to_ask_and_to_end") {
        return;
    }
    let (dir, a) = project("ssh");
    git(&a, &["remote", "set-url", "origin", &format!("ssh://host{}", dir.join("remote").display())]);
    write_records(&a);
    // A script of the user can have any name. One of them takes only a host and a command, so an option would break it.
    let only_host = "case $1 in -*) exit 1;; esac";
    // A command can start with `exec`, because git hands it to a shell.
    for (name, start, first, gets_options) in [
        ("ssh", "", "", true),
        ("my-script", "", "", true),
        ("with-exec", "exec ", "", true),
        ("only-host", "", only_host, false),
        ("only-host-with-exec", "exec ", only_host, false),
    ] {
        let (program, log) = stand_in_for_ssh(&dir, name, first);
        let mine = if gets_options { " -i my-key" } else { "" };
        git(&a, &["config", "core.sshCommand", &format!("{start}'{}'{mine}", program.display())]);
        add_to_log(&a, name);
        assert_eq!(save(&a), Ok(Saved::Pushed), "{name}");
        let calls = fs::read_to_string(log).unwrap();
        assert!(calls.contains("git-receive-pack"), "{calls}");
        for call in calls.lines() {
            assert_eq!(call.starts_with("-i my-key "), gets_options, "{call}");
            for option in ["BatchMode=yes", "ConnectTimeout=", "ServerAliveInterval="] {
                assert_eq!(call.contains(option), gets_options, "{call}");
            }
        }
    }
}

#[test]
fn a_partial_clone_downloads_the_files_of_a_save_without_a_question_and_before_it_changes_anything() {
    if !runs_without_ssh_settings(
        "a_partial_clone_downloads_the_files_of_a_save_without_a_question_and_before_it_changes_anything",
    ) {
        return;
    }
    let (dir, a) = project("partial");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    let old = log_of(&a);
    add_to_log(&a, "more");
    save(&a).unwrap();
    let remote = dir.join("remote");
    git(&remote, &["config", "uploadpack.allowFilter", "true"]);
    git(&remote, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    let (program, log) = stand_in_for_ssh(&dir, "ssh", "");
    let (setting, url) = (format!("core.sshCommand={}", program.display()), format!("ssh://host{}", remote.display()));
    // The plain `git fetch` of a person leaves the commits of the save here, without their files.
    for (name, refs) in
        [("new", "+refs/heads/main:refs/remotes/origin/main"), ("fetched", "+refs/heads/*:refs/remotes/origin/*")]
    {
        let clone =
            ["clone", "-q", "--filter=blob:none", "--single-branch", "--branch", "main", "-c", &setting, &url, name];
        git(&dir, &clone);
        let b = dir.join(name);
        git(&b, &["fetch", "-q", "origin", refs]);
        // An older version of a record. Git compares it with the earlier saves.
        write(&b, "plan/events.jsonl", &old);
        fs::remove_file(&log).unwrap();
        assert_eq!(restore(&b), Ok(Restored::Restored), "{name}");
        let calls = fs::read_to_string(&log).unwrap();
        assert!(calls.contains("git-upload-pack"), "{calls}");
        for call in calls.lines() {
            assert!(call.contains("BatchMode=yes") && call.contains("ServerAliveInterval="), "{name}: {call}");
        }
        assert_eq!(log_of(&b), log_of(&a));
        assert_eq!(plan(&b)["plan/ops/op1.json"], op("op1").as_bytes());

        // Another computer saves. This one only asks the remote, in the same quiet way.
        add_to_log(&a, &format!("after {name}"));
        save(&a).unwrap();
        add_to_log(&b, "mine");
        fs::remove_file(&log).unwrap();
        assert!(matches!(save(&b), Err(NotDone::OtherRecords(_))));
        for call in fs::read_to_string(&log).unwrap().lines() {
            assert!(call.contains("BatchMode=yes"), "{name}: {call}");
        }
    }
}

#[test]
fn a_partial_clone_needs_no_connection_for_each_earlier_save_or_record() {
    if !runs_without_ssh_settings("a_partial_clone_needs_no_connection_for_each_earlier_save_or_record") {
        return;
    }
    let (dir, a) = project("connections");
    let remote = dir.join("remote");
    git(&remote, &["config", "uploadpack.allowFilter", "true"]);
    git(&remote, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    write_records(&a);
    let old = log_of(&a);
    save(&a).unwrap();
    let (program, log) = stand_in_for_ssh(&dir, "ssh", "");
    let (setting, url) = (format!("core.sshCommand={}", program.display()), format!("ssh://host{}", remote.display()));
    let mut calls = vec![];
    for saves in [2, 12] {
        for n in 0..saves {
            add_to_log(&a, &format!("{saves} {n}"));
            write(&a, &format!("plan/ops/of-{saves}-{n}.json"), op(&format!("of-{saves}-{n}")));
            write_running(&a, n);
            work_on(&a, "pdd/op1/1", &format!("{saves} {n}"));
            save(&a).unwrap();
        }
        // One clone has the commits of the saves already, and the other one does not.
        for (name, single) in [("fetched", "--no-single-branch"), ("new", "--single-branch")] {
            let name = format!("{name}-{saves}");
            git(&dir, &["clone", "-q", "--filter=blob:none", single, "-c", &setting, &url, &name]);
            let b = dir.join(&name);
            write(&b, "plan/events.jsonl", &old);
            // The record of an earlier save as a restore writes it. So this one reads that record in every save.
            write(&b, "plan/ops/op1.json", without_mark(0));
            // No save lists this branch, so the restore reads the lists of all of them.
            git(&b, &["branch", "-q", "pdd/mine", "main"]);
            fs::remove_file(&log).unwrap();
            assert_eq!(restore(&b), Ok(Restored::Restored), "{name}");
            assert_eq!(git(&b, &["rev-parse", "pdd/mine"]), git(&b, &["rev-parse", "main"]));
            assert_eq!(plan(&b).len(), plan(&a).len());
            assert_eq!(fs::read_to_string(b.join("plan/ops/op1.json")).unwrap(), without_mark(saves - 1));
            calls.push(fs::read_to_string(&log).unwrap().lines().count());
        }
    }
    assert_eq!(calls[..2], calls[2..], "the number of connections grows with the saves: {calls:?}");
}

#[test]
fn a_file_of_the_project_in_plan_is_no_record_and_stops_no_restore() {
    let (dir, a) = project("own-files");
    for path in ["plan/notes.md", "plan/ops/readme.md", "plan/drawings/one.json"] {
        write(&a, path, "old\n");
        git(&a, &["add", "-f", path]);
    }
    git(&a, &["commit", "-qm", "notes"]);
    write_records(&a);
    save(&a).unwrap();
    write(&a, "plan/notes.md", "new\n");
    git(&a, &["commit", "-qam", "newer notes"]);
    git(&a, &["push", "-q", "origin", "main"]);
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(fs::read(b.join("plan/notes.md")).unwrap(), b"new\r\n");
    assert_eq!(fs::read(b.join("plan/events.jsonl")).unwrap(), fs::read(a.join("plan/events.jsonl")).unwrap());
}

#[test]
fn a_restore_does_not_move_a_branch_under_the_worktree_of_a_session() {
    let (dir, a) = project("worktree");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    git(&a, &["worktree", "add", "-q", ".pdd/work/op1-1", "pdd/op1/1"]);
    save(&a).unwrap();
    let b = computer(&dir, "b");
    restore(&b).unwrap();
    let two = work_on(&b, "pdd/op1/1", "two");
    save(&b).unwrap();
    let before = state(&a);
    let Err(NotDone::OtherRecords(why)) = restore(&a) else { panic!("the branch moved") };
    assert!(why.contains("pdd/op1/1") && why.contains(".pdd/work/op1-1"), "{why}");
    assert_eq!(state(&a), before);
    // Without the folder, no work can get lost there.
    fs::remove_dir_all(a.join(".pdd/work/op1-1")).unwrap();
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(git(&a, &["rev-parse", "pdd/op1/1"]), two);

    // A branch without a commit can be checked out too.
    let c = computer(&dir, "c");
    git(&c, &["symbolic-ref", "HEAD", "refs/heads/pdd/op1/1"]);
    assert!(matches!(restore(&c), Err(NotDone::OtherRecords(_))));
}

/// The state of a unit in an entry of the log.
fn unit_state(start: &str, commit: &str) -> Value {
    let at = json!({ "stage": "Code", "text": 1, "approved": false, "rounds_left": 1, "send_backs_left": 1 });
    json!({ "loop": at, "start": start, "commit": commit, "step": 1, "reasons": [], "not_reviewed": [] })
}

#[test]
fn a_save_carries_the_commits_that_the_log_names_for_a_unit_before_its_branches_move() {
    let (dir, a) = project("unit-log");
    let old = work_on(&a, "pdd/unit/u", "old");
    let commit = |parent: &str, text: &str| git(&a, &["commit-tree", "main^{tree}", "-p", parent, "-m", text]);
    let (replaced, new, statements) = (commit(&old, "replaced"), commit(&old, "new"), commit(&old, "statements"));
    let gone = "1".repeat(40);
    let log = |commit: &str| {
        let mut state = unit_state(&old, commit);
        (state["statements"], state["base"]) = (json!(statements), json!(gone));
        add_entry(&a, json!({ "type": "unit", "unit": "u", "state": state }));
    };
    log(&replaced);
    log(&new);
    assert_eq!(save(&a), Ok(Saved::Pushed));
    let parents = git(&dir.join("remote"), &["rev-parse", "pdd/records^@"]);
    let mut extra = [new.as_str(), &statements];
    extra.sort();
    assert_eq!(parents.lines().collect::<Vec<_>>(), [&old, extra[0], extra[1]], "only the newest entry counts");
    // The next save has them in its history already.
    write(&a, "plan/pending.jsonl", "{}\n");
    let first = git(&dir.join("remote"), &["rev-parse", "pdd/records"]);
    save(&a).unwrap();
    assert_eq!(git(&dir.join("remote"), &["rev-parse", "pdd/records^@"]), format!("{first}\n{old}"));
    fs::remove_dir_all(&a).unwrap();

    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(git(&b, &["rev-parse", "pdd/unit/u"]), old);
    for commit in [&new, &statements] {
        git(&b, &["branch", "-f", "--no-track", "pdd/unit/v", commit]);
    }
}

#[test]
fn a_computer_that_lost_all_its_records_does_not_save_that() {
    let (dir, a) = project("empty");
    write_records(&a);
    save(&a).unwrap();
    let (records, before) = (plan(&a), tip(&dir));
    let lose = || {
        for path in ["plan/events.jsonl", "plan/pending.jsonl", "plan/ops/op1.json", "plan/answers/op1.json"] {
            fs::remove_file(a.join(path)).unwrap();
        }
    };
    lose();
    let Err(NotDone::OtherRecords(why)) = save(&a) else { panic!("it saved the loss") };
    assert!(why.contains("Get the saved records back first"), "{why}");
    assert_eq!(tip(&dir), before);
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(plan(&a), records);
    // The way out also works when somebody deleted the branch on the remote.
    lose();
    git(&dir.join("remote"), &["update-ref", "-d", "refs/heads/pdd/records"]);
    assert!(matches!(save(&a), Err(NotDone::OtherRecords(_))));
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(plan(&a), records);
}

/// Put one entry into nested trees, as somebody who wants to do harm can: git itself would refuse some of these names.
fn tree_with(repo: &Path, mode: &str, path: &str, blob: &str) -> String {
    let mut parts = path.rsplit('/');
    let mut tree = git_reads(repo, &["mktree"], format!("{mode} blob {blob}\t{}\n", parts.next().unwrap()).as_bytes());
    for part in parts {
        tree = git_reads(repo, &["mktree"], format!("040000 tree {tree}\t{part}\n").as_bytes());
    }
    tree
}

#[test]
fn a_branch_that_somebody_else_wrote_is_refused_before_anything_is_written() {
    let (dir, a) = project("hostile");
    let blob = |text: &str| git_reads(&a, &["hash-object", "-w", "--stdin"], text.as_bytes());
    let main = git(&a, &["rev-parse", "main"]);
    let push = |mode: &str, path: &str, list: &str, content: &str| {
        let nested = tree_with(&a, mode, path, &blob(content));
        let entries = git(&a, &["ls-tree", &nested]);
        let entries = format!("{entries}\n100644 blob {}\tbranches-of-pdd\n", blob(list));
        let tree = git_reads(&a, &["mktree"], entries.as_bytes());
        let commit = git(&a, &["commit-tree", &tree, "-p", &main, "-m", "x"]);
        git(&a, &["push", "-q", "--force", "origin", &format!("{commit}:refs/heads/pdd/records")]);
    };
    let (good, good_record) = ("plan/ops/a.json", op("a"));
    let pair = format!("{main} pdd/x\n{main} pdd/x-y\n{main} pdd/x/1/2\n");
    let cases = [
        ("100644", "plan/../../outside", String::new(), "outside"),
        ("100644", "plan/ops/../../.git/config", String::new(), "config"),
        ("100644", "outside", String::new(), "outside"),
        ("100644", "plan/.git/config", String::new(), "config"),
        ("100644", "plan/operations/op2.toml", String::new(), "op2"),
        ("100644", "plan/notes.md", String::new(), "notes"),
        ("100644", "plan/Lock", String::new(), "Lock"),
        ("100644", "plan/controls.json", String::new(), "controls"),
        ("120000", good, String::new(), "a link"),
        ("100644", good, format!("{main} main\n"), "\"main\""),
        ("100644", good, format!("{main} pdd/../main\n"), "pdd/../main"),
        ("100644", good, format!("{main} pdd/records\n"), "pdd/records"),
        ("100644", good, format!("{} pdd/x\n", "1".repeat(40)), "pdd/x"),
        ("100644", good, pair, "pdd/x and another one"),
    ];
    let b = computer(&dir, "b");
    let before = state(&b);
    for (mode, path, list, named) in &cases {
        push(mode, path, list, if *path == good { &good_record } else { "../../outside" });
        let end = restore(&b);
        let Err(NotDone::Refused(why)) = end else { panic!("{path} {list}: {end:?}") };
        assert!(why.contains(named), "{why}");
        assert_eq!(state(&b), before, "{path} {list}");
    }
    // The path is fine, but the driver would use a part of the record for a path, as an option of git or to stop a process.
    let option = format!("--output={}", dir.join("outside").display());
    let repair = |base: &str, id: &str, wait: &str, unit: &str| {
        let tasks = json!([{ "id": id, "text": "" }]);
        json!([{ "repair": "split", "why": "", "cause": "", "base": base, "tasks": tasks, "waits": [wait], "units": [unit] }])
    };
    let postponed =
        |id: &str, after: &str| json!([{ "id": id, "finding": "", "reason": "", "due": "", "after": [after] }]);
    for (field, value, named) in [
        ("operation", json!("../../../outside"), "outside"),
        ("operation", json!("b"), "another operation"),
        ("state", json!(1), "not the record"),
        ("base", json!(option), "--output"),
        ("last_commit", json!(option), "--output"),
        ("repairs", repair(&option, "x", "y", "z"), "--output"),
        ("repairs", repair(&main, "../../outside", "y", "z"), "outside"),
        ("repairs", repair(&main, "x", "../../outside", "z"), "outside"),
        ("repairs", repair(&main, "x", "y", "../../outside"), "outside"),
        ("postponed", postponed("../../outside", "x"), "outside"),
        ("postponed", postponed("x", "../../outside"), "outside"),
        ("unit", json!("../../outside"), "outside"),
        ("phase", json!(3), "does not fit the log"),
        ("worktree", json!(b.join(".pdd/work/..")), "no folder of its sessions"),
        ("worktree", json!(b.join(".pdd/work/b-1")), "no folder of its sessions"),
        ("worktree", json!(dir.join("a-1")), "no folder of its sessions"),
    ] {
        let mut record: serde_json::Value = serde_json::from_str(&good_record).unwrap();
        record[field] = value;
        push("100644", good, "", &record.to_string());
        let end = restore(&b);
        let Err(NotDone::Refused(why)) = end else { panic!("{record}: {end:?}") };
        assert!(why.contains(good) && why.contains(named), "{why}");
        assert_eq!(state(&b), before, "{record}");
    }
    // The driver reads the log in several ways: each entry or only the newest, of each type or only of one, with both line ends.
    let log_with = |entries: &[Value]| {
        let log = dir.join("log");
        let _ = fs::remove_file(&log);
        for entry in entries {
            append_record(&log, entry).unwrap();
        }
        fs::read_to_string(log).unwrap()
    };
    let unit = |field: &str, value: &Value| {
        let mut state = unit_state(&main, &main);
        state[field] = value.clone();
        json!({ "type": "unit", "unit": "u", "state": state })
    };
    let good_unit = unit("yes_at", &json!(main));
    let bad = unit("yes_at", &json!(option));
    let other = json!({ "type": "other", "unit": "u", "state": { "yes_at": option } });
    let mut logs: Vec<(String, &str)> = ["start", "commit", "statements", "yes_at", "base"]
        .map(|field| (log_with(&[unit(field, &json!(option))]), "--output"))
        .into();
    logs.extend([
        (log_with(std::slice::from_ref(&bad)).replace('\n', "\r\n"), "--output"),
        (log_with(&[bad.clone(), good_unit.clone()]), "--output"),
        (log_with(&[other]), "--output"),
        // A person adds the end that is missing.
        (log_with(&[good_unit.clone(), bad]).trim_end().to_string(), "--output"),
        (log_with(&[json!({ "type": "unit", "unit": "../../outside", "state": unit_state(&main, &main) })]), "outside"),
        (log_with(&[json!({ "type": "unit", "unit": "u", "state": { "start": main, "commit": main } })]), "unit 'u'"),
        (log_with(&[unit("commit", &json!(1))]), "unit 'u'"),
        ("no entry\n".to_string(), "line 1"),
        (log_with(&[good_unit.clone(), good_unit.clone()]).lines().last().unwrap().to_string() + "\n", "hash chain"),
    ]);
    for (log, named) in &logs {
        push("100644", "plan/events.jsonl", "", log);
        let end = restore(&b);
        let Err(NotDone::Refused(why)) = end else { panic!("{log}: {end:?}") };
        assert!(why.contains("plan/events.jsonl") || why.contains("the log"), "{why}");
        assert!(why.contains(named) && !why.contains("/plan/events.jsonl"), "{why}");
        assert_eq!(state(&b), before, "{log}");
    }
    for (path, content) in [
        ("plan/answers/op1.json", "no answer".to_string()),
        ("plan/answers/op1.json", json!({ "operation": "op2", "block": 1, "text": "" }).to_string()),
        ("plan/answers/u.decision", json!({ "unit": "u", "text": 1, "decision": "burn" }).to_string()),
        ("plan/answers/u.decision", json!({ "unit": "v", "text": 1, "decision": "approve" }).to_string()),
    ] {
        push("100644", path, "", &content);
        let end = restore(&b);
        let Err(NotDone::Refused(why)) = end else { panic!("{content}: {end:?}") };
        assert!(why.contains(path), "{why}");
        assert_eq!(state(&b), before, "{content}");
    }

    assert!(!dir.join("outside").exists());
    // Any word of a command line can be in this field. The next run would stop each process with it.
    let mut record = running(0, Some("sleep"));
    record.state = "Planned".into();
    (record.operation, record.base, record.last_commit) = ("a".into(), Some(main.clone()), Some(main.clone()));
    record.worktree = Some("/another/computer/.pdd/work/a-1".into());
    push("100644", good, &format!("{main} pdd/x\n"), &serde_json::to_string(&record).unwrap());
    assert_eq!(restore(&b), Ok(Restored::Restored), "the same branch without the harm is fine");
    record.running = None;
    assert_eq!(load_record(&b, "a").unwrap(), Some(record));
}

#[test]
fn a_log_with_both_line_ends_and_a_decision_about_a_unit_come_back() {
    let (dir, a) = project("good-log");
    write_records(&a);
    let main = git(&a, &["rev-parse", "main"]);
    let mut state = unit_state(&main, &main);
    state["yes_at"] = json!(main);
    add_entry(&a, json!({ "type": "unit", "unit": "u", "state": state }));
    write(&a, "plan/answers/u.decision", json!({ "unit": "u", "text": 1, "decision": "approve" }).to_string());
    assert!(log_of(&a).windows(2).any(|w| w == b"\r\n"));
    assert_eq!(save(&a), Ok(Saved::Pushed));
    let b = computer(&dir, "b");
    assert_eq!(restore(&b), Ok(Restored::Restored));
    assert_eq!(log_of(&b), log_of(&a));
    assert_eq!(plan(&b)["plan/answers/u.decision"], plan(&a)["plan/answers/u.decision"]);
}

#[test]
fn a_save_refuses_what_no_computer_could_get_back() {
    let (dir, a) = project("no-way-back");
    write_records(&a);
    let refused = |named: &str| {
        let Err(NotDone::Failed(why)) = save(&a) else { panic!("it saved {named}") };
        assert!(why.contains(named), "{why}");
        assert_eq!(tip(&dir), "");
    };
    let good = log_of(&a);
    write(&a, "plan/events.jsonl", [&good[..], b"no entry\n"].concat());
    refused("plan/events.jsonl: line 3");
    write(&a, "plan/events.jsonl", good);
    write(&a, "plan/ops/op1.json", without_mark(1));
    refused("the log does not");
    step_in_log(&a, "Running", 1);
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn a_branch_with_a_name_below_that_of_a_deleted_one_comes_to_the_other_computer() {
    // The names before and after. Git cannot hold both at the same time.
    for (n, (old, new)) in [("pdd/x", "pdd/x/1"), ("pdd/x/1", "pdd/x")].into_iter().enumerate() {
        let (dir, a) = project(&format!("below-{n}"));
        write_records(&a);
        work_on(&a, old, "old");
        save(&a).unwrap();
        let (b, c) = (computer(&dir, "b"), computer(&dir, "c"));
        for other in [&b, &c] {
            restore(other).unwrap();
        }
        git(&a, &["branch", "-q", "-D", old]);
        work_on(&a, new, "new");
        let now = state(&a);
        assert_eq!(restore(&a), Ok(Restored::NewestAlready), "the old name is not lost");
        assert_eq!(state(&a), now);
        assert_eq!(save(&a), Ok(Saved::Pushed));

        if new == "pdd/x" {
            // It stops after the deletion of the old name, and the next call goes on.
            let lock = b.join(".git/refs/heads/pdd/x.lock");
            fs::write(&lock, "").unwrap();
            assert!(matches!(restore(&b), Err(NotDone::Failed(_))));
            assert_eq!(refs(&b, "refs/heads/pdd/"), "");
            fs::remove_file(&lock).unwrap();
        }
        assert_eq!(restore(&b), Ok(Restored::Restored));
        assert_eq!(refs(&b, "refs/heads/pdd/"), refs(&a, "refs/heads/pdd/"));
        assert_eq!(restore(&b), Ok(Restored::NewestAlready));

        // A branch that stays, because it is checked out. The error names it, and nothing changes.
        git(&c, &["worktree", "add", "-q", ".pdd/work/mine", old]);
        let before = state(&c);
        let Err(NotDone::OtherRecords(why)) = restore(&c) else { panic!("git held both names") };
        assert!(why.contains(&format!("the branch {old} on this computer")) && why.contains(new), "{why}");
        assert_eq!(state(&c), before);
    }

    // A local branch that no save knows, and one that is not below `pdd/`.
    for (n, mine) in ["pdd/op1", "pdd"].into_iter().enumerate() {
        let (dir, a) = project(&format!("above-{n}"));
        write_records(&a);
        work_on(&a, "pdd/op1/1", "one");
        save(&a).unwrap();
        let b = computer(&dir, "b");
        git(&b, &["branch", "-q", mine, "main"]);
        let before = state(&b);
        let Err(NotDone::OtherRecords(why)) = restore(&b) else { panic!("git held both names") };
        assert!(why.contains(&format!("the branch {mine} on this computer")), "{why}");
        assert_eq!(state(&b), before);
        git(&b, &["branch", "-q", "-D", mine]);
        assert_eq!(restore(&b), Ok(Restored::Restored));
    }
}

#[test]
fn a_link_among_the_records_of_this_computer_is_an_error() {
    let (dir, a) = project("local-link");
    write_records(&a);
    save(&a).unwrap();
    let b = computer(&dir, "b");
    fs::create_dir(dir.join("elsewhere")).unwrap();
    symlink(dir.join("elsewhere"), b.join("plan/ops")).unwrap();
    assert!(restore(&b).unwrap_err().to_string().contains("plan/ops"));
    assert!(save(&b).unwrap_err().to_string().contains("plan/ops"));
    assert_eq!(fs::read_dir(dir.join("elsewhere")).unwrap().count(), 0);
}
