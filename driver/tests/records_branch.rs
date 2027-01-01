//! The records of pdd on the branch `pdd/records` (proposal 0024, part 2). A local repository without a working tree stands in for
//! GitHub, and each clone of it stands in for one computer.

use pdd_driver::receipts::append_record;
use pdd_driver::records_branch::{restore, save, NotDone, Restored, Saved};
use serde_json::json;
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

/// Records with bytes that a filter for text would change.
fn write_records(repo: &Path) {
    write(repo, "plan/events.jsonl", b"{\"n\":1}\r\n{\"n\":2}\n\xff\0");
    write(repo, "plan/pending.jsonl", "");
    write(repo, "plan/ops/op1.json", "{}\r\n");
    write(repo, "plan/answers/op1.json", "yes\n");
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
    write(&b, "plan/events.jsonl", "other\n");
    let before = tip(&dir);
    let Err(NotDone::OtherRecords(why)) = save(&b) else { panic!("b saved") };
    assert!(why.contains("another computer saved"), "{why}");
    assert_eq!(tip(&dir), before);
    git(&b, &["branch", "-q", "-D", "pdd/looked"]);
    fs::remove_file(b.join("plan/events.jsonl")).unwrap();
    assert_eq!(restore(&b), Ok(Restored::Restored));
    write(&b, "plan/events.jsonl", "b\n");
    assert_eq!(save(&b), Ok(Saved::Pushed));
    write(&a, "plan/events.jsonl", "a\n");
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
    write(&b, "plan/events.jsonl", "more\n");
    fs::remove_file(b.join("plan/answers/op1.json")).unwrap();
    let two = work_on(&b, "pdd/op1/1", "two");
    // Two saves, so the records of `a` are not those of the save just before the last one.
    save(&b).unwrap();
    write(&b, "plan/events.jsonl", "even more\n");
    save(&b).unwrap();
    assert_eq!(restore(&a), Ok(Restored::Restored));
    assert_eq!(fs::read_to_string(a.join("plan/events.jsonl")).unwrap(), "even more\n");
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
    write(&b, "plan/ops/mine.json", "{}\r\n");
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
    write(&a, "plan/events.jsonl", "more\n");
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
    write(&a, "plan/events.jsonl", "even more\n");
    assert_eq!(save(&a), Ok(Saved::Pushed));
}

#[test]
fn a_restore_that_stopped_halfway_ends_with_the_second_call() {
    let (dir, a) = project("halfway");
    write_records(&a);
    write(&a, "plan/ops/op2.json", "{}");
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
        write(&a, "plan/events.jsonl", name);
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
    let (dir, a) = project("partial");
    write_records(&a);
    work_on(&a, "pdd/op1/1", "one");
    save(&a).unwrap();
    write(&a, "plan/events.jsonl", "more\n");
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
        write(&b, "plan/events.jsonl", b"{\"n\":1}\r\n{\"n\":2}\n\xff\0");
        fs::remove_file(&log).unwrap();
        assert_eq!(restore(&b), Ok(Restored::Restored), "{name}");
        let calls = fs::read_to_string(&log).unwrap();
        assert!(calls.contains("git-upload-pack"), "{calls}");
        for call in calls.lines() {
            assert!(call.contains("BatchMode=yes") && call.contains("ServerAliveInterval="), "{name}: {call}");
        }
        assert_eq!(fs::read(b.join("plan/events.jsonl")).unwrap(), b"more\n");
        assert_eq!(plan(&b)["plan/ops/op1.json"], b"{}\r\n");

        // Another computer saves. This one only asks the remote, in the same quiet way.
        write(&a, "plan/events.jsonl", format!("after {name}\n"));
        save(&a).unwrap();
        write(&b, "plan/events.jsonl", "mine\n");
        fs::remove_file(&log).unwrap();
        assert!(matches!(save(&b), Err(NotDone::OtherRecords(_))));
        for call in fs::read_to_string(&log).unwrap().lines() {
            assert!(call.contains("BatchMode=yes"), "{name}: {call}");
        }
        write(&a, "plan/events.jsonl", "more\n");
        save(&a).unwrap();
    }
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

#[test]
fn a_save_carries_the_commits_that_the_log_names_for_a_unit_before_its_branches_move() {
    let (dir, a) = project("unit-log");
    let old = work_on(&a, "pdd/unit/u", "old");
    let commit = |parent: &str, text: &str| git(&a, &["commit-tree", "main^{tree}", "-p", parent, "-m", text]);
    let (replaced, new, statements) = (commit(&old, "replaced"), commit(&old, "new"), commit(&old, "statements"));
    let gone = "1".repeat(40);
    let log = |commit: &str| {
        let state = json!({ "start": old, "commit": commit, "statements": statements, "yes_at": null, "base": gone });
        append_record(&a.join("plan/events.jsonl"), &json!({ "type": "unit", "unit": "u", "state": state })).unwrap();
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
    let push = |mode: &str, path: &str, list: &str| {
        let nested = tree_with(&a, mode, path, &blob("../../outside"));
        let entries = git(&a, &["ls-tree", &nested]);
        let entries = format!("{entries}\n100644 blob {}\tbranches-of-pdd\n", blob(list));
        let tree = git_reads(&a, &["mktree"], entries.as_bytes());
        let commit = git(&a, &["commit-tree", &tree, "-p", &main, "-m", "x"]);
        git(&a, &["push", "-q", "--force", "origin", &format!("{commit}:refs/heads/pdd/records")]);
    };
    let good = "plan/ops/a.json";
    let cases = [
        ("100644", "plan/../../outside", String::new(), "outside"),
        ("100644", "plan/ops/../../.git/config", String::new(), "config"),
        ("100644", "outside", String::new(), "outside"),
        ("100644", "plan/.git/config", String::new(), "config"),
        ("100644", "plan/operations/op2.toml", String::new(), "op2"),
        ("100644", "plan/notes.md", String::new(), "notes"),
        ("100644", "plan/Lock", String::new(), "Lock"),
        ("120000", good, String::new(), "a link"),
        ("100644", good, format!("{main} main\n"), "\"main\""),
        ("100644", good, format!("{main} pdd/../main\n"), "pdd/../main"),
        ("100644", good, format!("{main} pdd/records\n"), "pdd/records"),
        ("100644", good, format!("{} pdd/x\n", "1".repeat(40)), "pdd/x"),
    ];
    let b = computer(&dir, "b");
    let before = state(&b);
    for (mode, path, list, named) in &cases {
        push(mode, path, list);
        let end = restore(&b);
        let Err(NotDone::Refused(why)) = end else { panic!("{path} {list}: {end:?}") };
        assert!(why.contains(named), "{why}");
        assert_eq!(state(&b), before, "{path} {list}");
    }
    assert!(!dir.join("outside").exists());
    push("100644", good, &format!("{main} pdd/x\n"));
    assert_eq!(restore(&b), Ok(Restored::Restored), "the same branch without the harm is fine");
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
