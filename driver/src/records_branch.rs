//! The records of pdd on the branch `pdd/records` of the remote, so that another computer can go on with a run (proposal 0024,
//! part 2).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). Each save is one commit. It holds the records, and a file with the
//! name and the commit of each local branch `pdd/...`. Its first parent is the save before it. Its other parents are the commits
//! of those branches, so one push of one branch carries all that the records name.
//!
//! Everybody who can push to the repository can write this branch. So `restore` checks all of it before it writes anything.
//!
//! `save` changes nothing that the driver watches during a run (`own_writes.rs`). `restore` writes to `plan/`, so it is only for a
//! time when no run goes on.

use crate::cloud::{remote_git, HANDOUTS};
use crate::gates::TempDir;
use crate::git::{git, git_bytes, git_line};
use crate::operation::log_path;
use crate::waits::is_in;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;

const REMOTE: &str = "origin";
const BRANCH: &str = "refs/heads/pdd/records";

/// The file in each save that lists the branches: a commit, a space and a name on each line.
const BRANCH_LIST: &str = "branches-of-pdd";

/// The last save that this computer made or got back.
const LAST: &str = "refs/pdd/records";
/// A save whose push did not end well. The remote may have it all the same.
const SENT: &str = "refs/pdd/records-sent";
/// The save that `restore` writes back now. It stays when `restore` stops halfway.
const HALF: &str = "refs/pdd/records-restoring";

/// Where `restore` writes a file before it gets its name. The end of the name says that it is no record.
const PART: &str = "plan/.restoring.part";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saved {
    Pushed,
    /// Nothing changed since the last save.
    NothingNew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored {
    Restored,
    /// The remote has no saved records.
    NoBranch,
    /// This computer has the newest records already.
    NewestAlready,
}

/// Why nothing was saved or restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotDone {
    /// This computer and the remote have different records. A second try does not help.
    OtherRecords(String),
    /// The saved branch holds something that pdd does not write there.
    Refused(String),
    /// Something else, for example a remote that is away. A second try may help.
    Failed(String),
}

impl fmt::Display for NotDone {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (NotDone::OtherRecords(why) | NotDone::Refused(why) | NotDone::Failed(why)) = self;
        f.write_str(why)
    }
}

impl std::error::Error for NotDone {}

impl From<String> for NotDone {
    fn from(why: String) -> NotDone {
        NotDone::Failed(why)
    }
}

/// Whether the file at `path` is a record: not a file of the project, not about the run that goes on now, and not the half of a
/// file that the driver still writes. A file system can take `Lock` and `lock` for one name, so the case does not count.
fn is_record(path: &str) -> bool {
    let project_or_run = ["plan/operations", "plan/units", "plan/steps.toml", "plan/lock", HANDOUTS];
    let top = path.split('/').take(2).collect::<Vec<_>>().join("/");
    !project_or_run.iter().any(|p| p.eq_ignore_ascii_case(&top))
        && !path.split('/').any(|part| part.ends_with(".part") || part.ends_with(".json.tmp"))
}

/// Whether `path` stays in `plan/` and git and a list of lines can hold it.
fn is_plain_path(path: &str) -> bool {
    let plain = |part: &str| !["", ".", ".."].contains(&part) && !part.eq_ignore_ascii_case(".git");
    path.starts_with("plan/") && path.split('/').all(plain) && !path.chars().any(char::is_control)
}

fn failed(what: &str, why: impl fmt::Display) -> String {
    format!("cannot {what}: {why}")
}

/// The output of a command that must succeed. `input` comes from a file, so a long one cannot block the command.
fn output(mut command: Command, input: &[u8], what: &str) -> Result<Vec<u8>, String> {
    let scratch = TempDir::new("input").map_err(|e| failed(what, e))?;
    let file = scratch.path().join("input");
    fs::write(&file, input).map_err(|e| failed(what, e))?;
    command.stdin(fs::File::open(&file).map_err(|e| failed(what, e))?);
    let out = command.output().map_err(|e| failed(what, e))?;
    out.status.success().then_some(out.stdout).ok_or(failed(what, String::from_utf8_lossy(&out.stderr).trim()))
}

fn git_with_input(repo: &Path, args: &[&str], input: &[u8], what: &str) -> Result<Vec<u8>, String> {
    let mut command = git(repo);
    command.args(args);
    output(command, input, what)
}

fn over_network(repo: &Path, args: &[&str], what: &str) -> Result<Vec<u8>, String> {
    let mut command = remote_git(repo);
    command.args(args);
    output(command, b"", what)
}

/// The commit of the branch on the remote, or `None` when the remote has no such branch.
fn remote_tip(repo: &Path) -> Result<Option<String>, String> {
    let out = over_network(repo, &["ls-remote", REMOTE, BRANCH], "look at the saved records")?;
    let text = String::from_utf8_lossy(&out).into_owned();
    // Git also lists a longer name that ends in this one.
    let tip = text.lines().filter_map(|l| l.split_once('\t')).find(|(_, name)| *name == BRANCH);
    Ok(tip.map(|(commit, _)| commit.to_string()))
}

fn read_ref(repo: &Path, name: &str) -> Result<Option<String>, String> {
    let commit = git_line(repo, &["for-each-ref", "--format=%(objectname)", name])?;
    Ok((!commit.is_empty()).then_some(commit))
}

/// Change all these references, or none of them.
fn change_refs(repo: &Path, changes: &[String]) -> Result<(), String> {
    let input = changes.join("\n") + "\n";
    git_with_input(repo, &["update-ref", "--stdin"], input.as_bytes(), "change the branches").map(|_| ())
}

/// This computer has the records of `commit` now.
fn remember(repo: &Path, commit: &str) -> Result<(), String> {
    let mut changes = vec![format!("update {LAST} {commit}")];
    for name in [SENT, HALF] {
        if read_ref(repo, name)?.is_some() {
            changes.push(format!("delete {name}"));
        }
    }
    change_refs(repo, &changes)
}

/// The last save that this computer made or got back. A push can reach the remote when its answer does not come back. Then the
/// remote has the save that this computer sent, and not one of another computer.
fn last_save(repo: &Path, tip: Option<&str>) -> Result<Option<String>, String> {
    let sent = read_ref(repo, SENT)?;
    if let (Some(sent), Some(tip)) = (sent, tip) {
        if sent == tip {
            change_refs(repo, &[format!("update {LAST} {sent}"), format!("delete {SENT}")])?;
        }
    }
    read_ref(repo, LAST)
}

/// The path of each record on this computer.
fn local_records(repo: &Path) -> Result<Vec<String>, String> {
    let (mut dirs, mut records) = (vec!["plan".to_string()], vec![]);
    while let Some(dir) = dirs.pop() {
        match fs::symlink_metadata(repo.join(&dir)) {
            Ok(m) if m.is_dir() => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(_) => return Err(format!("{dir} is not a directory")),
            Err(e) => return Err(format!("{dir}: {e}")),
        }
        for entry in fs::read_dir(repo.join(&dir)).map_err(|e| format!("{dir}: {e}"))? {
            let entry = entry.map_err(|e| format!("{dir}: {e}"))?;
            let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
            if !is_record(&path) {
                continue;
            }
            if entry.file_name().to_str().is_none() || !is_plain_path(&path) {
                return Err(format!("{path:?} has a name that pdd cannot save"));
            }
            let kind = entry.file_type().map_err(|e| format!("{path}: {e}"))?;
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file() {
                records.push(path);
            } else {
                return Err(format!("{path} is a link or another special file, and pdd saves only plain files"));
            }
        }
    }
    records.sort();
    Ok(records)
}

/// The hash that git gives the bytes of each file. With `store`, git keeps the bytes too. A file that went away since it was
/// listed is left out.
fn hashes(repo: &Path, paths: &[String], store: bool) -> Result<BTreeMap<String, String>, String> {
    let scratch = TempDir::new("records").map_err(|e| e.to_string())?;
    let (mut names, mut copies) = (vec![], String::new());
    for path in paths {
        let bytes = match fs::read(repo.join(path)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            read => read.map_err(|e| format!("{path}: {e}"))?,
        };
        let copy = scratch.path().join(names.len().to_string());
        fs::write(&copy, bytes).map_err(|e| format!("{}: {e}", copy.display()))?;
        copies += &format!("{}\n", copy.display());
        names.push(path.clone());
    }
    // Without filters, so no `.gitattributes` changes a byte.
    let args = ["hash-object", "--no-filters", "--stdin-paths", "-w"];
    let args = if store { &args[..] } else { &args[..3] };
    let out = git_with_input(repo, args, copies.as_bytes(), "read the records")?;
    Ok(names.into_iter().zip(String::from_utf8_lossy(&out).lines().map(str::to_string)).collect())
}

/// Each local branch `pdd/...` with its commit. A local copy of the branch with the records is none of them.
fn local_branches(repo: &Path) -> Result<BTreeMap<String, String>, String> {
    let out = git_bytes(repo, &["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/pdd/"])?;
    let text = String::from_utf8(out).map_err(|_| "a branch has a name that is not UTF-8")?;
    let branches = text.lines().filter_map(|l| l.split_once(' ')).filter(|(_, name)| *name != BRANCH);
    Ok(branches.map(|(commit, name)| (name.trim_start_matches("refs/heads/").into(), commit.into())).collect())
}

/// One tree with the records and the list of the branches.
fn tree(
    repo: &Path,
    records: &BTreeMap<String, String>,
    branches: &BTreeMap<String, String>,
) -> Result<String, String> {
    let list: String = branches.iter().map(|(name, commit)| format!("{commit} {name}\n")).collect();
    let store = ["hash-object", "-w", "--no-filters", "--stdin"];
    let list = git_with_input(repo, &store, list.as_bytes(), "store the list of the branches")?;
    let mut entries = format!("100644 {}\t{BRANCH_LIST}\0", String::from_utf8_lossy(&list).trim());
    entries.extend(records.iter().map(|(path, hash)| format!("100644 {hash}\t{path}\0")));
    let scratch = TempDir::new("index").map_err(|e| e.to_string())?;
    let with_index = |args: &[&str], input: &[u8]| {
        let mut command = git(repo);
        command.args(args).env("GIT_INDEX_FILE", scratch.path().join("index"));
        output(command, input, "store the records")
    };
    with_index(&["update-index", "-z", "--index-info"], entries.as_bytes())?;
    Ok(String::from_utf8_lossy(&with_index(&["write-tree"], b"")?).trim().to_string())
}

/// Save the records on the branch `pdd/records` of the remote.
pub fn save(repo: &Path) -> Result<Saved, NotDone> {
    if read_ref(repo, HALF)?.is_some() {
        return Err("getting the saved records back stopped halfway: get them back again before a save"
            .to_string()
            .into());
    }
    let mut paths = local_records(repo)?;
    // The driver writes the log first, then the record, and makes a branch before a record names it. So in the other order, a save
    // during a run never has a record that is ahead of the log or names a branch that the save does not have.
    let log = log_path(Path::new("")).display().to_string();
    paths.sort_by_key(|p| *p == log);
    let (before_log, log) = paths.split_at(paths.iter().position(|p| *p == log).unwrap_or(paths.len()));
    let mut records = hashes(repo, before_log, true)?;
    records.extend(hashes(repo, log, true)?);
    let branches = local_branches(repo)?;
    let tree = tree(repo, &records, &branches)?;
    let unchanged = |last: &Option<String>| match last {
        Some(last) => git_line(repo, &["rev-parse", "--verify", &format!("{last}^{{tree}}")]).map(|t| t == tree),
        None => Ok(records.is_empty() && branches.is_empty()),
    };
    if read_ref(repo, SENT)?.is_none() && unchanged(&read_ref(repo, LAST)?)? {
        return Ok(Saved::NothingNew);
    }
    let tip = remote_tip(repo)?;
    let last = last_save(repo, tip.as_deref())?;
    let known = |tip: &str| last.as_ref().is_some_and(|last| is_in(repo, tip, last));
    let of_another = || {
        NotDone::OtherRecords(
            "another computer saved its records on the branch pdd/records, and this computer does not have them. Nothing was saved, \
             so that no records are lost"
                .into(),
        )
    };
    if tip.as_deref().is_some_and(|tip| !known(tip)) {
        return Err(of_another());
    }
    // The save before may have reached the remote after all.
    if tip.is_some() && tip == last && unchanged(&last)? {
        return Ok(Saved::NothingNew);
    }
    let mut parents: Vec<&String> = last.iter().collect();
    for commit in branches.values() {
        if !parents.contains(&commit) {
            parents.push(commit);
        }
    }
    let who = ["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"];
    let mut args =
        [&who[..], &["commit-tree", "--no-gpg-sign", &tree, "-m", "chore: save the records of pdd"]].concat();
    args.extend(parents.iter().flat_map(|p| ["-p", p.as_str()]));
    let commit = git_line(repo, &args)?;
    change_refs(repo, &[format!("update {SENT} {commit}")])?;
    let what = format!("{commit}:{BRANCH}");
    let push = ["push", "-q", "--no-follow-tags", "--recurse-submodules=no", REMOTE, &what];
    if let Err(why) = over_network(repo, &push, "push the records") {
        match remote_tip(repo) {
            Ok(Some(tip)) if tip == commit => {}
            Ok(Some(tip)) if !known(&tip) => return Err(of_another()),
            _ => return Err(why.into()),
        }
    }
    remember(repo, &commit)?;
    Ok(Saved::Pushed)
}

/// What one save holds.
struct Save {
    /// For the path of each record, the hash of its bytes.
    records: BTreeMap<String, String>,
    branches: BTreeMap<String, String>,
}

/// Read a save, and refuse all of it when a part of it is nothing that `save` writes.
fn read_save(repo: &Path, commit: &str) -> Result<Save, NotDone> {
    let refused = |what: String| NotDone::Refused(format!("the branch pdd/records is not used, because {what}"));
    let out = git_bytes(repo, &["ls-tree", "-r", "-z", "--full-tree", commit])?;
    let entries = String::from_utf8(out).map_err(|_| refused("it has a file name that is not UTF-8".into()))?;
    let (mut records, mut list) = (BTreeMap::new(), None);
    for entry in entries.split_terminator('\0') {
        let (about, path) = entry.split_once('\t').unwrap_or_default();
        let (mode, hash) = (about.split(' ').next().unwrap_or_default(), about.rsplit(' ').next().unwrap_or_default());
        if mode != "100644" {
            return Err(refused(format!("{path:?} in it is a link or another thing that is no plain file")));
        }
        if path == BRANCH_LIST {
            list = Some(hash.to_string());
        } else if is_plain_path(path) && is_record(path) {
            records.insert(path.to_string(), hash.to_string());
        } else {
            return Err(refused(format!("{path:?} in it is no record of pdd")));
        }
    }
    let list = list.ok_or_else(|| refused(format!("the file {BRANCH_LIST} is not in it")))?;
    let list = String::from_utf8_lossy(&git_bytes(repo, &["cat-file", "blob", &list])?).into_owned();
    let parents = git_bytes(repo, &["rev-parse", &format!("{commit}^@")])?;
    let parents = String::from_utf8_lossy(&parents).into_owned();
    let mut branches = BTreeMap::new();
    for line in list.lines() {
        let (at, name) = line.split_once(' ').unwrap_or_default();
        let full = format!("refs/heads/{name}");
        let is_name = name.starts_with("pdd/") && git_bytes(repo, &["check-ref-format", &full]).is_ok();
        if !is_name || full == BRANCH {
            return Err(refused(format!("it names the branch {name:?}, which is no branch of the work of pdd")));
        }
        if !parents.lines().any(|p| p == at) {
            return Err(refused(format!("it does not hold the commit of the branch {name}")));
        }
        branches.insert(name.to_string(), at.to_string());
    }
    Ok(Save { records, branches })
}

/// The hashes that these paths had in any save up to `commit`, each with its path.
fn saved_versions(repo: &Path, commit: &str, paths: &[&String]) -> Result<BTreeSet<(String, String)>, String> {
    let ask = |lines: String| -> Result<Vec<Option<String>>, String> {
        let args = ["cat-file", "--batch-check=%(objectname)"];
        let out = git_with_input(repo, &args, lines.as_bytes(), "read the earlier saves")?;
        let hash = |l: &str| (!l.ends_with(" missing")).then(|| l.to_string());
        Ok(String::from_utf8_lossy(&out).lines().map(hash).collect())
    };
    let history = git_bytes(repo, &["rev-list", "--first-parent", commit])?;
    let history = String::from_utf8_lossy(&history).into_owned();
    // The first parent of the first save can be a commit of the project.
    let lists = ask(history.lines().map(|c| format!("{c}:{BRANCH_LIST}\n")).collect())?;
    let saves = history.lines().zip(lists).take_while(|(_, list)| list.is_some()).map(|(c, _)| c);
    let wanted: Vec<(&str, &String)> = saves.flat_map(|c| paths.iter().map(move |p| (c, *p))).collect();
    let found = ask(wanted.iter().map(|(c, p)| format!("{c}:{p}\n")).collect())?;
    Ok(wanted.iter().zip(found).filter_map(|((_, p), hash)| Some((p.to_string(), hash?))).collect())
}

/// The changes that bring the local branches to those of the save. A branch that the save does not list stays.
fn branch_changes(repo: &Path, save: &Save, commit: &str) -> Result<Vec<String>, NotDone> {
    let local = local_branches(repo)?;
    // This fails when no branch is checked out.
    let checked_out = git_line(repo, &["symbolic-ref", "-q", "HEAD"]).unwrap_or_default();
    let mut changes = vec![];
    for (name, at) in &local {
        let saved = save.branches.get(name);
        if !is_in(repo, at, saved.map_or(commit, String::as_str)) {
            return Err(NotDone::OtherRecords(format!(
                "the branch {name} on this computer has work that is not in the saved records. Nothing was changed"
            )));
        }
        let Some(saved) = saved.filter(|saved| *saved != at) else { continue };
        if checked_out == format!("refs/heads/{name}") {
            return Err(NotDone::OtherRecords(format!(
                "the branch {name} is checked out here, and the saved one is newer. Check out another branch first. Nothing was \
                 changed"
            )));
        }
        changes.push(format!("update refs/heads/{name} {saved} {at}"));
    }
    let new = save.branches.iter().filter(|(name, _)| !local.contains_key(*name));
    changes.extend(new.map(|(name, at)| format!("create refs/heads/{name} {at}")));
    Ok(changes)
}

/// Put the bytes that git has under `hash` at `path`, whole or not at all.
fn write_record(repo: &Path, path: &str, hash: &str) -> Result<(), String> {
    let bytes = git_bytes(repo, &["cat-file", "blob", hash])?;
    let (part, file) = (repo.join(PART), repo.join(path));
    let write = || {
        fs::create_dir_all(file.parent().unwrap_or(repo))?;
        // A call that stopped can have left it. A new file, so nothing is written through a link.
        let _ = fs::remove_file(&part);
        fs::OpenOptions::new().write(true).create_new(true).open(&part)?.write_all(&bytes)?;
        fs::rename(&part, &file)
    };
    write().map_err(|e| format!("{path}: {e}"))
}

/// Get the saved records and the local branches back. Not while a run goes on.
pub fn restore(repo: &Path) -> Result<Restored, NotDone> {
    let tip = remote_tip(repo)?;
    let last = last_save(repo, tip.as_deref())?;
    let half = read_ref(repo, HALF)?;
    if tip.is_some() && tip != last {
        let fetch = ["fetch", "-q", "--no-tags", "--no-write-fetch-head", "--no-recurse-submodules", REMOTE, BRANCH];
        over_network(repo, &fetch, "fetch the saved records")?;
    }
    let Some(mut commit) = tip.or_else(|| half.clone()) else { return Ok(Restored::NoBranch) };
    // The remote can be behind this computer, for example when somebody put the branch back.
    if let Some(last) = last.as_ref().filter(|last| is_in(repo, &commit, last)) {
        commit = last.clone();
    }
    let paths = local_records(repo)?;
    // With no record at all, this computer lost them after its last save.
    if half.is_none() && last.as_ref() == Some(&commit) && !paths.is_empty() {
        return Ok(Restored::NewestAlready);
    }

    let save = read_save(repo, &commit)?;
    let local = hashes(repo, &paths, false)?;
    let other: Vec<&String> = local.iter().filter(|(p, h)| save.records.get(*p) != Some(*h)).map(|(p, _)| p).collect();
    let versions = saved_versions(repo, &commit, &other)?;
    if let Some(path) = other.iter().find(|p| !versions.contains(&(p.to_string(), local[**p].clone()))) {
        return Err(NotDone::OtherRecords(format!(
            "{path} on this computer is not in the saved records, in no version of them. Nothing was changed"
        )));
    }
    let mut changes = branch_changes(repo, &save, &commit)?;
    let missing: Vec<_> = save.records.iter().filter(|(path, hash)| local.get(*path) != Some(*hash)).collect();
    let gone: Vec<_> = other.iter().filter(|path| !save.records.contains_key(**path)).collect();
    if changes.is_empty() && missing.is_empty() && gone.is_empty() {
        remember(repo, &commit)?;
        return Ok(Restored::NewestAlready);
    }

    // The branches first, because the records name their commits.
    changes.push(format!("update {HALF} {commit}"));
    change_refs(repo, &changes)?;
    for (path, hash) in missing {
        write_record(repo, path, hash)?;
    }
    // Each of these is in an earlier save, for example an answer that a run took since then.
    for path in gone {
        fs::remove_file(repo.join(path)).map_err(|e| format!("{path}: {e}"))?;
    }
    remember(repo, &commit)?;
    Ok(Restored::Restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own_writes::OwnWrites;

    #[test]
    fn a_save_changes_nothing_that_the_driver_watches() {
        let dir = TempDir::new("records-test").unwrap();
        let (repo, remote) = (dir.path().join("project"), dir.path().join("remote"));
        fs::create_dir_all(repo.join("plan/ops")).unwrap();
        fs::write(repo.join("plan/ops/op1.json"), "{}").unwrap();
        git_bytes(dir.path(), &["init", "-q", "--bare", "remote"]).unwrap();
        git_bytes(&repo, &["init", "-q"]).unwrap();
        git_bytes(&repo, &["remote", "add", REMOTE, remote.to_str().unwrap()]).unwrap();
        let commit = ["-c", "user.name=t", "-c", "user.email=t@invalid", "commit", "-q", "--allow-empty", "-m", "x"];
        git_bytes(&repo, &commit).unwrap();
        git_bytes(&repo, &["branch", "pdd/op1/1"]).unwrap();
        let mut writes = OwnWrites::open(&repo).unwrap();
        assert_eq!(save(&repo), Ok(Saved::Pushed));
        assert_eq!(writes.changed_by_others(), Ok(None));
    }
}
