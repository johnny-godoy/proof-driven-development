//! The records of pdd on the branch `pdd/records` of the remote, so that another computer can go on with a run (proposal 0024,
//! part 2).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). Each save is one commit. It holds the records, and a file with the
//! name and the commit of each local branch `pdd/...`. Its first parent is the save before it. Its other parents are the commits
//! of those branches, and the commits that the log names for the units when no branch has them yet. So one push of one branch
//! carries all that the records name.
//!
//! Everybody who can push to the repository can write this branch. So `restore` checks the form of all of it before it writes
//! anything. It reads the log, the records and the answers with the same functions as the driver (`check_records`), and it looks
//! at each field that the driver uses in a path, hands to git or uses to find a process. `save` does the same check, so each
//! save can come back.
//!
//! This check has a limit: it looks at the form of the records, and nothing shows who wrote them. The hash chain of the log has
//! no secret, so everybody who can push can also write a log that says that a task is done, or an answer in the name of the
//! owner. So do not count a restored end of a task, answer or decision before the gates ran again or the owner saw it. A proof
//! of who wrote the records is the step `signed-evidence` of the plan.
//!
//! `save` changes nothing that the driver watches during a run (`own_writes.rs`). `restore` writes to `plan/`, so it is only for a
//! time when no run goes on.

use crate::answer::Answer;
use crate::cloud::remote_git;
use crate::gates::TempDir;
use crate::git::{git, git_bytes, git_line};
use crate::operation::{check_log, check_record, log_path, valid_operation, OpRecord, LEFT_ANSWERS};
use crate::receipts::{decode_line, read_log};
use crate::repair::new_tasks;
use crate::unit_decision::UnitDecision;
use crate::unit_state::{unit_states, UnitState};
use crate::waits::is_in;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

const REMOTE: &str = "origin";
const BRANCH: &str = "refs/heads/pdd/records";

/// The start of each fetch of the branch. With an empty `--refmap`, git does not also write `refs/remotes/origin/pdd/records`. It
/// could not do that in a clone that still has the old name `refs/remotes/origin/pdd/records/1`, and then the fetch would fail.
const FETCH: [&str; 6] = ["fetch", "-q", "--refmap=", "--no-tags", "--no-write-fetch-head", "--no-recurse-submodules"];

/// The file in each save that lists the branches: a commit, a space and a name on each line.
const BRANCH_LIST: &str = "branches-of-pdd";

/// The last save that this computer made or got back.
const LAST: &str = "refs/pdd/records";
/// One reference for each save whose push did not end well, with a number as the name, so the newest is the last one. The remote may
/// have it all the same, or get it later. When one of them arrives, the older ones go away. The newer ones cannot arrive after that,
/// because each push names the commit that it replaces. But they stay until a later save is on the remote, because the newest can be
/// the only copy of the newest records.
const SENT: &str = "refs/pdd/records-sent/";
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

/// The directory with a record for each operation.
const OPS: &str = "plan/ops";
/// The blocks that wait for a person.
const PENDING: &str = "plan/pending.jsonl";

/// Whether the driver writes a record at `path`. `plan/` can hold files of the project too, and those are in the history of the
/// project. The lock and the requests for cloud sessions are only about the run that goes on now. `plan/controls.json` says which gates
/// rejected their controls on this computer. Another computer has other programs, and somebody could forge the file, so each
/// computer runs the controls itself.
fn is_record(path: &str) -> bool {
    if ["plan/events.jsonl", PENDING].contains(&path) {
        return true;
    }
    match path.rsplit_once('/') {
        Some((OPS, name)) => name.ends_with(".json"),
        Some((LEFT_ANSWERS, name)) => name.ends_with(".json") || name.ends_with(".decision"),
        _ => false,
    }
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

/// Git for a command that uses the network, or that can use it: in a partial clone, git downloads a missing object when a command
/// reads it. So each command that reads a save, or a commit that may not be here, goes through this function.
fn over_network(repo: &Path, args: &[&str], input: &[u8], what: &str) -> Result<Vec<u8>, String> {
    let mut command = remote_git(repo);
    command.args(args);
    output(command, input, what)
}

/// The bytes of each of these files of a save, in the same order.
fn saved_bytes(repo: &Path, hashes: &[&str]) -> Result<Vec<Vec<u8>>, String> {
    let input: String = hashes.iter().map(|hash| format!("{hash}\n")).collect();
    let out = over_network(repo, &["cat-file", "--batch"], input.as_bytes(), "read the saved records")?;
    // For each file: "<hash> blob <size>", a new line, the bytes and a new line.
    let (mut rest, mut files) = (&out[..], vec![]);
    for hash in hashes {
        let file = rest.iter().position(|b| *b == b'\n').and_then(|end| {
            let size = std::str::from_utf8(&rest[..end]).ok()?.strip_prefix(&format!("{hash} blob "))?.parse().ok()?;
            let (bytes, after) = rest[end + 1..].split_at_checked(size)?;
            rest = after.strip_prefix(b"\n")?;
            Some(bytes.to_vec())
        });
        files.push(file.ok_or_else(|| failed("read the saved records", format!("git does not have the file {hash}")))?);
    }
    Ok(files)
}

/// Download the files of these saves that a partial clone does not have, all at once. Git by itself opens a connection for each.
/// `wanted` says for the hash of a file whether the caller needs it.
fn download_files(repo: &Path, saves: &[&str], wanted: impl Fn(&str) -> bool) -> Result<(), String> {
    let what = "fetch the files of the saved records";
    let list = ["rev-list", "--objects", "--no-object-names", "--missing=print", "--stdin"];
    let trees: String = saves.iter().map(|commit| format!("{commit}^{{tree}}\n")).collect();
    let objects = String::from_utf8_lossy(&over_network(repo, &list, trees.as_bytes(), what)?).into_owned();
    let missing = objects.lines().filter_map(|l| l.strip_prefix('?')).filter(|hash| wanted(hash));
    let missing: String = missing.map(|hash| format!("{hash}\n")).collect();
    if missing.is_empty() {
        return Ok(());
    }
    // The remote needs no list of the commits that are here to send single files.
    let fetch =
        ["-c", "fetch.negotiationAlgorithm=noop", "fetch", "-q", "--no-tags", "--no-filter", "--no-write-fetch-head"];
    let args = [&fetch[..], &["--no-recurse-submodules", "--stdin", REMOTE]].concat();
    over_network(repo, &args, missing.as_bytes(), what).map(|_| ())
}

/// The commit of the branch on the remote, or `None` when the remote has no such branch.
fn remote_tip(repo: &Path) -> Result<Option<String>, String> {
    let out = over_network(repo, &["ls-remote", REMOTE, BRANCH], b"", "look at the saved records")?;
    let text = String::from_utf8_lossy(&out).into_owned();
    // Git also lists a longer name that ends in this one.
    let tip = text.lines().filter_map(|l| l.split_once('\t')).find(|(_, name)| *name == BRANCH);
    Ok(tip.map(|(commit, _)| commit.to_string()))
}

/// The branch on the remote that leaves no place for the branch `pdd/records`, for example `pdd/records/1`. Git cannot hold a branch
/// and another one whose name goes on after it with a slash.
fn branch_in_the_way(repo: &Path) -> Result<Option<String>, String> {
    let (above, below) = ("refs/heads/pdd", format!("{BRANCH}/"));
    let args = ["ls-remote", REMOTE, above, &format!("{below}*")];
    let out = over_network(repo, &args, b"", "look at the branches of the remote")?;
    let text = String::from_utf8_lossy(&out).into_owned();
    let mut names = text.lines().filter_map(|l| l.split_once('\t')).map(|(_, name)| name);
    let found = names.find(|name| *name == above || name.starts_with(&below));
    Ok(found.map(|name| name.trim_start_matches("refs/heads/").to_string()))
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

/// The remote has `commit`, or had it, and this computer has its records now. Nothing of a save that was only sent is missing in it.
fn remember(repo: &Path, commit: &str) -> Result<(), String> {
    let mut changes = vec![format!("update {LAST} {commit}")];
    changes.extend(sent_saves(repo)?.iter().map(|(name, _)| format!("delete {name}")));
    if read_ref(repo, HALF)?.is_some() {
        changes.push(format!("delete {HALF}"));
    }
    change_refs(repo, &changes)
}

/// The saves of this computer whose push did not end well, each as its reference and its commit. The newest is the last one.
fn sent_saves(repo: &Path) -> Result<Vec<(String, String)>, String> {
    let out = git_bytes(repo, &["for-each-ref", "--sort=refname", "--format=%(refname) %(objectname)", SENT])?;
    let text = String::from_utf8_lossy(&out).into_owned();
    Ok(text.lines().filter_map(|l| l.split_once(' ')).map(|(name, commit)| (name.into(), commit.into())).collect())
}

/// Keep a save before its push.
fn keep_sent(repo: &Path, sent_before: &[(String, String)], commit: &str) -> Result<(), String> {
    let newest = sent_before.last().and_then(|(name, _)| name.strip_prefix(SENT)?.parse::<u64>().ok());
    change_refs(repo, &[format!("create {SENT}{:010} {commit}", newest.map_or(0, |n| n + 1))])
}

/// The last save that this computer made or got back. A push can reach the remote when its answer does not come back. Then the
/// remote has the save that this computer sent, and not one of another computer.
fn last_save(repo: &Path, tip: Option<&str>) -> Result<Option<String>, String> {
    let sent = sent_saves(repo)?;
    if let Some((tip, arrived)) = tip.and_then(|tip| Some((tip, sent.iter().rposition(|(_, s)| s == tip)?))) {
        let forget = sent[..=arrived].iter().map(|(name, _)| format!("delete {name}"));
        change_refs(repo, &[format!("update {LAST} {tip}")].into_iter().chain(forget).collect::<Vec<_>>())?;
    }
    read_ref(repo, LAST)
}

/// The newest save that only this computer has. Call it after `last_save`, which takes out the ones that arrived.
fn newest_sent(repo: &Path) -> Result<Option<String>, String> {
    Ok(sent_saves(repo)?.pop().map(|(_, commit)| commit))
}

/// The path of each record on this computer.
fn local_records(repo: &Path) -> Result<Vec<String>, String> {
    let mut records = vec![];
    for dir in ["plan", OPS, LEFT_ANSWERS] {
        match fs::symlink_metadata(repo.join(dir)) {
            Ok(m) if m.is_dir() => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(_) => return Err(format!("{dir} is not a directory")),
            Err(e) => return Err(format!("{dir}: {e}")),
        }
        for entry in fs::read_dir(repo.join(dir)).map_err(|e| format!("{dir}: {e}"))? {
            let entry = entry.map_err(|e| format!("{dir}: {e}"))?;
            let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
            let kind = entry.file_type().map_err(|e| format!("{path}: {e}"))?;
            if !is_record(&path) || kind.is_dir() {
                continue;
            }
            if entry.file_name().to_str().is_none() || !is_plain_path(&path) {
                return Err(format!("{path:?} has a name that pdd cannot save"));
            }
            if !kind.is_file() {
                return Err(format!("{path} is a link or another special file, and pdd saves only plain files"));
            }
            records.push(path);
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

/// Whether `text` is the full hash of a commit. Git would take another text for an option or for a name.
fn is_hash(text: &str) -> bool {
    text.len() >= 40 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// The fields of the state of a unit that name a commit.
const COMMITS_OF_A_UNIT: [&str; 5] = ["start", "commit", "statements", "yes_at", "base"];

fn commits_of(state: &UnitState) -> impl Iterator<Item = &String> {
    [&state.start, &state.commit]
        .into_iter()
        .chain([&state.statements, &state.yes_at, &state.base].into_iter().flatten())
}

/// The part of the log that the driver can read. A last line without an end is no entry: a crash can leave one, and a person removes
/// it before the next run. But when only the end is missing, a person can add it, so such a line counts.
fn entries(log: &[u8]) -> Vec<u8> {
    let (whole, rest) = log.split_at(log.iter().rposition(|b| *b == b'\n').map_or(0, |end| end + 1));
    match std::str::from_utf8(rest).map(str::trim_end) {
        Ok(line) if decode_line(line).is_ok() => [whole, line.as_bytes(), b"\n"].concat(),
        _ => whole.to_vec(),
    }
}

/// What the files of a save say, after the check of all of them.
struct Checked {
    /// For the path of each record of an operation, that record.
    ops: BTreeMap<String, OpRecord>,
    /// The commits that the newest entry of each unit in the log names.
    of_units: BTreeSet<String>,
}

/// Check the files of a save as the driver reads them later, or say what is wrong. For each path, `files` has the bytes.
///
/// Nobody reads `plan/pending.jsonl` strictly: the driver only looks there for the name and the phase of an operation.
fn check_records(files: &BTreeMap<String, Vec<u8>>) -> Result<Checked, String> {
    // The functions of the driver read the log from a repository. This folder stands in for it.
    let scratch = TempDir::new("log").map_err(|e| e.to_string())?;
    let (dir, log) = (scratch.path(), log_path(scratch.path()));
    let write = |bytes: &[u8]| {
        fs::create_dir_all(dir.join("plan")).and_then(|()| fs::write(&log, bytes)).map_err(|e| format!("the log: {e}"))
    };
    if let Some(bytes) = files.get(&log_name()) {
        write(&entries(bytes))?;
    }
    let in_plan = |why: String| why.replace(&format!("{}/", dir.display()), "");
    check_log(dir).map_err(in_plan)?;
    let read = read_log(&log).map_err(|p| in_plan(format!("{}: {}", p.file, p.reason)))?;
    let mut lines: BTreeMap<String, String> = BTreeMap::new();
    for (line, entry) in read.lines.iter().zip(&read.entries) {
        let content: Value = serde_json::from_slice(&entry.content).map_err(|e| format!("{}: {e}", log_name()))?;
        if let Some(why) = wrong_in_entry(&content) {
            return Err(format!("{} {why}", log_name()));
        }
        if let Some(operation) = content["operation"].as_str() {
            *lines.entry(operation.to_string()).or_default() += &format!("{line}\n");
        }
    }
    let states = unit_states(dir).map_err(in_plan)?;
    for (unit, state) in &states {
        state.at.core().map_err(|why| format!("{}, unit '{unit}': {why}", log_name()))?;
    }
    let mut ops = BTreeMap::new();
    for (path, bytes) in files {
        if is_op(path) {
            let record = read_op(path, bytes)?;
            // Only the entries of this operation, because the check reads the log again for each record.
            write(lines.get(&record.operation).map_or("", String::as_str).as_bytes())?;
            check_record(dir, &record).map_err(|why| format!("{path} does not fit the log: {}", in_plan(why)))?;
            ops.insert(path.clone(), record);
        } else if let Some(name) = path.strip_prefix(LEFT_ANSWERS) {
            if !is_answer(name.trim_start_matches('/'), bytes) {
                return Err(format!("{path} is no answer and no decision for the task or the unit of this name"));
            }
        }
    }
    Ok(Checked { ops, of_units: states.values().flat_map(commits_of).cloned().collect() })
}

/// What is wrong in this entry of the log. The driver reads the commits of a unit also from older entries, and it does not look at the
/// type of each entry (`last_approval` in `protected_files.rs`). So this looks at every entry that names a unit.
fn wrong_in_entry(entry: &Value) -> Option<String> {
    let unit = entry["unit"].as_str()?;
    if !valid_operation(unit) {
        return Some(format!("names the unit {unit:?}, which is no name of a unit"));
    }
    let mut commits = COMMITS_OF_A_UNIT.iter().filter_map(|field| entry["state"][field].as_str());
    let commit = commits.find(|commit| !is_hash(commit))?;
    Some(format!("names the commit {commit:?} of the unit {unit}, which is no hash"))
}

/// Whether `bytes` are what `pdd answer` or `pdd decide` leaves in the file `name`.
fn is_answer(name: &str, bytes: &[u8]) -> bool {
    let (of, kind) = name.rsplit_once('.').unwrap_or_default();
    let named = match kind {
        "json" => serde_json::from_slice::<Answer>(bytes).map(|a| a.operation),
        _ => serde_json::from_slice::<UnitDecision>(bytes).map(|d| d.unit),
    };
    valid_operation(of) && named.is_ok_and(|named| named == of)
}

/// Read the record of an operation from its file `path`, or say why it is not one that the driver wrote. The driver makes paths and
/// arguments of git from some of its fields, so one that somebody else wrote could do harm.
fn read_op(path: &str, bytes: &[u8]) -> Result<OpRecord, String> {
    let record: OpRecord =
        serde_json::from_slice(bytes).map_err(|e| format!("{path} is not the record of an operation: {e}"))?;
    match what_is_wrong(path, &record) {
        Some(why) => Err(why),
        None => Ok(record),
    }
}

fn what_is_wrong(path: &str, record: &OpRecord) -> Option<String> {
    let name = &record.operation;
    if !valid_operation(name) || path != format!("{OPS}/{name}.json") {
        return Some(format!("{path} is the record of another operation, {name:?}"));
    }
    let mut commits =
        [&record.base, &record.last_commit].into_iter().flatten().chain(record.repairs.iter().map(|r| &r.base));
    if let Some(commit) = commits.find(|commit| !is_hash(commit)) {
        return Some(format!("{path} names the commit {commit:?}, which is no hash"));
    }
    let tasks = record.postponed.iter().map(|p| &p.id).chain(new_tasks(record).map(|t| &t.id));
    let waits = record.repairs.iter().flat_map(|r| r.waits.iter().chain(&r.units));
    let waits = waits.chain(record.postponed.iter().flat_map(|p| &p.after)).chain(&record.unit);
    if let Some(id) = tasks.chain(waits).find(|id| !valid_operation(id)) {
        return Some(format!("{path} names the task or the unit {id:?}, which is no name of one"));
    }
    let is_own = |folder: &str| {
        let folder = Path::new(folder);
        let phase = folder.file_name().and_then(|f| f.to_str()?.strip_prefix(name.as_str())?.strip_prefix('-'));
        phase.is_some_and(|phase| phase.parse::<u32>().is_ok())
            && folder.parent().is_some_and(|p| p.ends_with(".pdd/work"))
    };
    if let Some(folder) = record.worktree.as_ref().filter(|folder| !is_own(folder)) {
        return Some(format!("{path} names the folder {folder:?}, which is no folder of its sessions"));
    }
    None
}

/// This record as another computer gets it, or `None` when that is the same. `running` names the processes of a session or a gate on
/// the computer that saved, and the next run stops each process with that name. On another computer those are never its own.
fn without_processes(mut record: OpRecord) -> Option<OpRecord> {
    record.running.take().map(|_| record)
}

/// Those of the commits `named` that no commit of `carried` has in its history. A commit that is not on this computer is left
/// out: no save can carry it.
fn not_carried(repo: &Path, named: &BTreeSet<String>, carried: &[&String]) -> Result<Vec<String>, String> {
    let (what, format) = ("look at the commits of the units", "--batch-check=%(objecttype) %(objectname)");
    let input: String = named.iter().map(|c| format!("{c}\n")).collect();
    let here = over_network(repo, &["cat-file", format], input.as_bytes(), what)?;
    let here = String::from_utf8_lossy(&here).into_owned();
    let here: Vec<&str> = here.lines().filter_map(|l| l.strip_prefix("commit ")).collect();
    if here.is_empty() {
        return Ok(vec![]);
    }
    let input: String =
        here.iter().map(|c| format!("{c}\n")).chain(carried.iter().map(|c| format!("^{c}\n"))).collect();
    let new = git_with_input(repo, &["rev-list", "--stdin"], input.as_bytes(), what)?;
    let new = String::from_utf8_lossy(&new).into_owned();
    let new: BTreeSet<&str> = new.lines().collect();
    Ok(here.into_iter().filter(|c| new.contains(c)).map(str::to_string).collect())
}

/// The path of the log in the repository.
fn log_name() -> String {
    log_path(Path::new("")).display().to_string()
}

/// The path and the hash of each file that the commit has at one of these paths. A path that ends in `/` is a directory.
fn files_at(repo: &Path, commit: &str, paths: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let args = [&["ls-tree", "-r", "-z", "--full-tree", commit, "--"], paths].concat();
    let out = over_network(repo, &args, b"", "read the files of a save")?;
    // "<mode> <type> <hash>\t<path>"
    let text = String::from_utf8_lossy(&out).into_owned();
    let files = text.split_terminator('\0').filter_map(|entry| entry.split_once('\t'));
    Ok(files.map(|(about, path)| (path.into(), about.rsplit(' ').next().unwrap_or_default().into())).collect())
}

/// What this computer lost of the save `last`, and what a person can do about it. `here` has the path of each record on this
/// computer, and `log` is its log. The driver deletes only answers, so each other record of the save must be here. The log only
/// grows, so it must start with the one of the save. A last line without an end is no entry, and a person may have removed it.
fn lost_since(repo: &Path, last: &str, here: &BTreeSet<&str>, log: Option<&[u8]>) -> Result<Option<String>, String> {
    let saved = files_at(repo, last, &["plan/"])?;
    if here.is_empty() && !saved.is_empty() {
        return Ok(Some("the records of pdd on this computer are gone. Get the saved records back first".into()));
    }
    let gone = |path: &str| Ok(Some(format!("{path} on this computer is gone. Get the saved records back first")));
    let name = log_name();
    if let Some(hash) = saved.get(&name) {
        let Some(log) = log else { return gone(&name) };
        let saved = saved_bytes(repo, &[hash])?.concat();
        let entries = saved.iter().rposition(|b| *b == b'\n').map_or(0, |end| end + 1);
        if !log.starts_with(&saved[..entries]) {
            return Ok(Some(format!(
                "{name} on this computer does not go on from the saved one. Move it out of plan/ and get the saved records back first"
            )));
        }
    }
    let stays = |path: &str| path == PENDING || is_op(path);
    saved.keys().find(|path| stays(path) && !here.contains(path.as_str())).map_or(Ok(None), |path| gone(path))
}

/// How often `save` reads the records before it gives up, and how long it waits in between.
const READS: u32 = 20;
const BETWEEN_READS: Duration = Duration::from_millis(50);

/// What this computer has at one moment.
struct Now {
    /// For the path of each record, the hash of its bytes. Git has the bytes.
    records: BTreeMap<String, String>,
    branches: BTreeMap<String, String>,
    log: Option<Vec<u8>>,
}

/// Read the records and the branches, also while a run writes to them.
///
/// The driver writes the log first. After it, it writes the record of an operation or moves the branch of a unit. So at each moment, a
/// record is at most one step behind the log, and the branch of a unit is never ahead of it. Both stay true here only when no entry
/// came to the log while this read the rest, so it reads all of it again when one did. The driver makes the branch of a session
/// before a record names it, so the branches come after the records. The branch of a unit can be behind the log. So the save also
/// carries the commits that the log names for the units. A run also adds lines to `plan/pending.jsonl`, and half of one would spoil
/// the next one, so this looks at that file in the same way.
///
/// `meanwhile` is what a run does after the records are read, and again after the branches are. Only a test does something there.
fn read_now(repo: &Path, meanwhile: &mut dyn FnMut()) -> Result<Now, String> {
    let grows = || -> Result<[Option<Vec<u8>>; 2], String> {
        let read = |path: &str| match fs::read(repo.join(path)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            read => read.map(Some).map_err(|e| format!("{path}: {e}")),
        };
        Ok([read(&log_name())?, read(PENDING)?])
    };
    for _ in 0..READS {
        // Before the list of the files, because a run can also make the record of a new operation.
        let before = grows()?;
        let records = hashes(repo, &local_records(repo)?, true)?;
        meanwhile();
        let branches = local_branches(repo)?;
        meanwhile();
        let after = grows()?;
        if before == after {
            let [log, _] = after;
            return Ok(Now { records, branches, log });
        }
        sleep(BETWEEN_READS);
    }
    Err("the run writes to its log all the time, so the records do not fit together. Save again".into())
}

/// Save the records on the branch `pdd/records` of the remote. A run can go on at the same time.
pub fn save(repo: &Path) -> Result<Saved, NotDone> {
    save_while(repo, &mut || ())
}

fn save_while(repo: &Path, meanwhile: &mut dyn FnMut()) -> Result<Saved, NotDone> {
    if read_ref(repo, HALF)?.is_some() {
        return Err("getting the saved records back stopped halfway: get them back again before a save"
            .to_string()
            .into());
    }
    let Now { records, branches, log } = read_now(repo, meanwhile)?;
    let tree = tree(repo, &records, &branches)?;
    let unchanged = |last: &Option<String>| match last {
        Some(last) => git_line(repo, &["rev-parse", "--verify", &format!("{last}^{{tree}}")]).map(|t| t == tree),
        None => Ok(records.is_empty() && branches.is_empty()),
    };
    if sent_saves(repo)?.is_empty() && unchanged(&read_ref(repo, LAST)?)? {
        return Ok(Saved::NothingNew);
    }
    let tip = remote_tip(repo)?;
    let last = last_save(repo, tip.as_deref())?;
    // Each save goes on from the one before it. So this needs no commit that is not here.
    let saves = last.as_ref().map(|last| git_bytes(repo, &["rev-list", "--first-parent", last])).transpose()?;
    let saves = String::from_utf8_lossy(&saves.unwrap_or_default()).into_owned();
    let known = |tip: &str| saves.lines().any(|save| save == tip);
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
    // A save that did not reach the remote goes on from the last one, so it has the newest records.
    if let Some(newest) = newest_sent(repo)?.or_else(|| last.clone()) {
        let here = records.keys().map(String::as_str).collect();
        if let Some(lost) = lost_since(repo, &newest, &here, log.as_deref())? {
            return Err(NotDone::OtherRecords(format!(
                "{lost}. Nothing was saved, so that the last save stays as it is"
            )));
        }
    }
    // The save before may have reached the remote after all.
    if tip.is_some() && tip == last && unchanged(&last)? {
        return Ok(Saved::NothingNew);
    }
    // No computer could get a save with something else in it back. After the check for a loss, which names a better way out.
    let of_units = check_records(&files_of(repo, &records)?)?.of_units;
    let mut parents: Vec<&String> = last.iter().collect();
    for commit in branches.values() {
        if !parents.contains(&commit) {
            parents.push(commit);
        }
    }
    let of_units = not_carried(repo, &of_units, &parents)?;
    parents.extend(&of_units);
    let who = ["-c", "user.name=pdd", "-c", "user.email=pdd@invalid"];
    let mut args =
        [&who[..], &["commit-tree", "--no-gpg-sign", &tree, "-m", "chore: save the records of pdd"]].concat();
    args.extend(parents.iter().flat_map(|p| ["-p", p.as_str()]));
    let commit = git_line(repo, &args)?;
    let sent_before = sent_saves(repo)?;
    keep_sent(repo, &sent_before, &commit)?;
    let what = format!("{commit}:{BRANCH}");
    let push = ["push", "-q", "--no-follow-tags", "--recurse-submodules=no", REMOTE, &what];
    if let Err(why) = over_network(repo, &push, b"", "push the records") {
        match remote_tip(repo) {
            Ok(Some(tip)) if tip == commit => {}
            // An earlier save of this computer arrived just now. The new one goes on from it. This ends, because the second call
            // starts with no earlier save that can still arrive.
            Ok(Some(tip)) if sent_before.iter().any(|(_, sent)| *sent == tip) => return save(repo),
            Ok(Some(tip)) if !known(&tip) => return Err(of_another()),
            Ok(None) => {
                let Ok(Some(name)) = branch_in_the_way(repo) else { return Err(why.into()) };
                return Err(NotDone::Failed(format!(
                    "cannot save the records on the branch pdd/records, because the remote has the branch {name}, and git cannot \
                     hold both names at the same time. Rename or delete {name} on the remote, and save again"
                )));
            }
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
    /// Each record of an operation that `restore` does not write byte for byte, because it named a process.
    without_processes: BTreeMap<String, OpRecord>,
}

/// Whether the record of an operation is at `path`.
fn is_op(path: &str) -> bool {
    path.rsplit_once('/').is_some_and(|(dir, _)| dir == OPS)
}

/// The bytes of each of these records, whose hashes git has.
fn files_of(repo: &Path, records: &BTreeMap<String, String>) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let bytes = saved_bytes(repo, &records.values().map(String::as_str).collect::<Vec<_>>())?;
    Ok(records.keys().cloned().zip(bytes).collect())
}

/// Read a save, and refuse all of it when a part of it is nothing that `save` writes.
fn read_save(repo: &Path, commit: &str) -> Result<Save, NotDone> {
    let refused = |what: String| NotDone::Refused(format!("the branch pdd/records is not used, because {what}"));
    let out = over_network(repo, &["ls-tree", "-r", "-z", "--full-tree", commit], b"", "read the saved records")?;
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
    download_files(repo, &[commit], |_| true)?;
    let list = list.ok_or_else(|| refused(format!("the file {BRANCH_LIST} is not in it")))?;
    let list = String::from_utf8_lossy(&saved_bytes(repo, &[&list])?.concat()).into_owned();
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
    // Git could make the first of the two, and then `restore` would stop halfway on every call.
    let above = |name: &String| name.match_indices('/').map(|(i, _)| name[..i].to_string()).collect::<Vec<_>>();
    if let Some(name) = branches.keys().flat_map(above).find(|above| branches.contains_key(above)) {
        return Err(refused(format!(
            "it names the branch {name} and another one below that name, and git cannot hold both"
        )));
    }
    let checked = check_records(&files_of(repo, &records)?).map_err(refused)?;
    let without = checked.ops.into_iter().filter_map(|(path, op)| Some((path, without_processes(op)?))).collect();
    Ok(Save { records, branches, without_processes: without })
}

/// The record of an operation on this computer, when it names no process, so that an earlier `restore` can have written it.
fn restored_op(repo: &Path, path: &str) -> Option<OpRecord> {
    let record: OpRecord = serde_json::from_slice(&fs::read(repo.join(path)).ok()?).ok()?;
    record.running.is_none().then_some(record)
}

/// The first of these files that no save up to `commit` has with the same bytes. For each path, `local` has the hash of its bytes.
/// This reads only the lists of the files, because in a partial clone each file would be a download of its own. Only a record of an
/// operation that is in none of them is compared with the files too: `restore` writes it without its processes.
fn in_no_save(repo: &Path, commit: &str, mut local: BTreeMap<&str, &str>) -> Result<Option<String>, String> {
    let history = git_bytes(repo, &["rev-list", "--first-parent", commit])?;
    let history = String::from_utf8_lossy(&history).into_owned();
    let (mut saves, mut versions) = (vec![], BTreeSet::new());
    for save in history.lines() {
        if local.is_empty() {
            break;
        }
        let saved = files_at(repo, save, &[&[BRANCH_LIST], &local.keys().copied().collect::<Vec<_>>()[..]].concat())?;
        // The first parent of the first save can be a commit of the project.
        if !saved.contains_key(BRANCH_LIST) {
            break;
        }
        local.retain(|path, hash| saved.get(*path).map(String::as_str) != Some(*hash));
        saves.push(save);
        versions.extend(saved.into_iter().filter(|(path, _)| is_op(path)));
    }
    versions.retain(|(path, _)| local.contains_key(path.as_str()));
    let wanted: BTreeSet<&str> = versions.iter().map(|(_, hash)| hash.as_str()).collect();
    if !wanted.is_empty() {
        download_files(repo, &saves, |hash| wanted.contains(hash))?;
        let bytes = saved_bytes(repo, &versions.iter().map(|(_, hash)| hash.as_str()).collect::<Vec<_>>())?;
        for ((path, _), bytes) in versions.iter().zip(&bytes) {
            let saved = serde_json::from_slice(bytes).ok().and_then(without_processes);
            if saved.is_some() && saved == restored_op(repo, path) {
                local.remove(path.as_str());
            }
        }
    }
    Ok(local.keys().next().map(|path| path.to_string()))
}

/// Get the earlier saves too when a shallow clone has only the last ones. Git shows no parents for the oldest save that is here,
/// and a plain fetch does not bring them, because the commit itself is here.
fn fetch_earlier_saves(repo: &Path, commit: &str) -> Result<(), String> {
    let list = repo.join(git_line(repo, &["rev-parse", "--git-path", "shallow"])?);
    let cuts = match fs::read_to_string(&list) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        read => read.map_err(|e| format!("{}: {e}", list.display()))?,
    };
    let history = git_bytes(repo, &["rev-list", "--first-parent", commit])?;
    let history = String::from_utf8_lossy(&history).into_owned();
    // The end of the history can also be a commit of the project, and then all saves are here.
    let Some(oldest) = history.lines().last().filter(|oldest| cuts.lines().any(|cut| cut == *oldest)) else {
        return Ok(());
    };
    if files_at(repo, oldest, &[BRANCH_LIST])?.is_empty() {
        return Ok(());
    }
    // All of the history: with a part of it, a branch of this computer could look as if the save did not contain it.
    let args = [&FETCH[..], &["--unshallow", REMOTE, BRANCH]].concat();
    over_network(repo, &args, b"", "fetch the earlier saves").map(|_| ())
}

/// Each branch that is checked out, with the folder: in the main checkout, or in a worktree such as that of a session. A worktree
/// whose folder is gone does not count.
fn checked_out(repo: &Path) -> Result<BTreeMap<String, String>, String> {
    let out = git_bytes(repo, &["worktree", "list", "--porcelain"])?;
    let text = String::from_utf8_lossy(&out).into_owned();
    let of_worktree = |about: &str| {
        let value = |key: &str| about.lines().find_map(|l| l.strip_prefix(key)).map(str::to_string);
        let is_gone = about.lines().any(|l| l.split(' ').next() == Some("prunable"));
        if is_gone {
            return None;
        }
        Some((value("branch refs/heads/")?, value("worktree ")?))
    };
    Ok(text.split("\n\n").filter_map(of_worktree).collect())
}

/// The path of the record of the operation that the branch `name` belongs to, when it can be one of an operation.
fn record_of_branch(name: &str) -> Option<String> {
    let (operation, _) = name.strip_prefix("pdd/")?.rsplit_once('/')?;
    valid_operation(operation).then(|| format!("{OPS}/{operation}.json"))
}

/// Whether the next session of the operation with this record makes the branch `name` itself, so that it must not be there.
///
/// An operation that has no base yet starts from the base branch, and git makes the branch of its live phase then. When there was one
/// before, the driver deleted it on purpose (`start_again`). A branch of an earlier phase stays for ever, and a step of a unit moves
/// its branch also when it is there already.
fn is_made_anew(record: &[u8], name: &str) -> bool {
    serde_json::from_slice::<OpRecord>(record)
        .is_ok_and(|r| r.unit.is_none() && r.base.is_none() && name == format!("pdd/{}/{}", r.operation, r.phase))
}

/// Those of the branches `names` that a save up to `commit` lists.
fn listed_before(repo: &Path, commit: &str, names: &BTreeSet<&str>) -> Result<BTreeSet<String>, String> {
    if names.is_empty() {
        return Ok(BTreeSet::new());
    }
    let history = git_bytes(repo, &["rev-list", "--first-parent", commit])?;
    let history = String::from_utf8_lossy(&history).into_owned();
    let (mut saves, mut lists) = (vec![], BTreeSet::new());
    for save in history.lines() {
        // The first parent of the first save can be a commit of the project.
        let Some(list) = files_at(repo, save, &[BRANCH_LIST])?.remove(BRANCH_LIST) else { break };
        saves.push(save);
        lists.insert(list);
    }
    download_files(repo, &saves, |hash| lists.contains(hash))?;
    let lists = saved_bytes(repo, &lists.iter().map(String::as_str).collect::<Vec<_>>())?.concat();
    let lists = String::from_utf8_lossy(&lists).into_owned();
    let listed = lists.lines().filter_map(|l| l.split_once(' ')).map(|(_, name)| name);
    Ok(listed.filter(|name| names.contains(name)).map(str::to_string).collect())
}

/// The branches in the list of the save `commit` that this computer lost, each with its commit. One that the driver deleted on
/// purpose is not lost.
fn branches_gone(repo: &Path, commit: &str) -> Result<BTreeMap<String, String>, String> {
    let files = files_at(repo, commit, &[BRANCH_LIST])?;
    let list = saved_bytes(repo, &files.values().map(String::as_str).collect::<Vec<_>>())?.concat();
    let list = String::from_utf8_lossy(&list).into_owned();
    let local = local_branches(repo)?;
    let on_purpose = |name: &str| {
        record_of_branch(name).is_some_and(|p| fs::read(repo.join(p)).is_ok_and(|record| is_made_anew(&record, name)))
    };
    let gone = list.lines().filter_map(|l| l.split_once(' '));
    let gone = gone.filter(|(_, name)| !local.contains_key(*name) && !on_purpose(name));
    Ok(gone.map(|(at, name)| (name.to_string(), at.to_string())).collect())
}

/// Whether git cannot hold both branches, because the name of one goes on after the other one with a slash.
fn exclude_each_other(one: &str, other: &str) -> bool {
    let is_below = |below: &str, above: &str| below.strip_prefix(above).is_some_and(|rest| rest.starts_with('/'));
    is_below(one, other) || is_below(other, one)
}

/// The first local branch that leaves no place for one of the branches `wanted`, with that one. `goes` are the local branches
/// that go away before. This also looks at a local branch `pdd` and at a local copy of `pdd/records`.
fn local_in_the_way<'a>(
    repo: &Path,
    wanted: impl Iterator<Item = &'a String>,
    goes: &BTreeSet<&str>,
) -> Result<Option<(String, &'a String)>, String> {
    let out = git_bytes(repo, &["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads/pdd"])?;
    let text = String::from_utf8_lossy(&out).into_owned();
    let stay: Vec<&str> = text.lines().filter(|name| !goes.contains(name)).collect();
    let pair = |name: &'a String| Some((stay.iter().find(|s| exclude_each_other(s, name))?.to_string(), name));
    Ok(wanted.filter_map(pair).next())
}

/// What a restore does to the local branches, as commands for `git update-ref`. Git refuses to delete a branch and to make one below
/// its name in the same call, so the deletions come first.
#[derive(Default)]
struct BranchChanges {
    deletions: Vec<String>,
    others: Vec<String>,
}

/// The changes that bring the local branches to those of the save. A branch that an earlier save lists and this one does not was
/// deleted since then, so it goes away here too, if it is not checked out. Its commit stays in the history of the save. Another
/// branch that the save does not list stays. A branch that the next session makes itself goes away in any case. A save during
/// the start of a session can list such a branch beside the older record.
///
/// The commit of each local branch must be in the history of the save, and not only in that of the saved branch: the driver can
/// delete a branch and make it again from another commit, and then the save before still holds the old one.
fn branch_changes(repo: &Path, save: &Save, commit: &str) -> Result<BranchChanges, NotDone> {
    let local = local_branches(repo)?;
    let (mut changes, mut goes) = (BranchChanges::default(), BTreeSet::new());
    for (name, at) in &local {
        if !is_in(repo, at, commit) {
            return Err(NotDone::OtherRecords(format!(
                "the branch {name} on this computer has work that is not in the saved records. Nothing was changed"
            )));
        }
    }
    let in_use = checked_out(repo)?;
    let mut made_anew = BTreeSet::new();
    for name in local.keys().chain(save.branches.keys()) {
        if let Some(hash) = record_of_branch(name).and_then(|path| save.records.get(&path)) {
            if is_made_anew(&saved_bytes(repo, &[hash])?.concat(), name) {
                made_anew.insert(name.as_str());
            }
        }
    }
    let not_listed = local.keys().map(String::as_str).filter(|name| !save.branches.contains_key(*name)).collect();
    let deleted = listed_before(repo, commit, &not_listed)?;
    for (name, at) in &local {
        match in_use.get(name) {
            // Git would not make the branch again, so the task could not start.
            Some(folder) if made_anew.contains(name.as_str()) => {
                return Err(NotDone::OtherRecords(format!(
                    "the branch {name} is checked out in {folder}, and in the saved records its task starts again with a new \
                     branch of this name. Check out another branch there first, or remove that worktree. Nothing was changed"
                )));
            }
            None if made_anew.contains(name.as_str()) || deleted.contains(name) => {
                changes.deletions.push(format!("delete refs/heads/{name} {at}"));
                goes.insert(name.as_str());
            }
            _ => {}
        }
    }
    let wanted = save.branches.iter().filter(|(name, _)| !made_anew.contains(name.as_str()));
    let wanted: Vec<_> = wanted.filter(|(name, saved)| local.get(*name) != Some(*saved)).collect();
    if let Some((name, saved)) = local_in_the_way(repo, wanted.iter().map(|(name, _)| *name), &goes)? {
        return Err(NotDone::OtherRecords(format!(
            "the branch {name} on this computer leaves no place for the saved branch {saved}, because git cannot hold both names at \
             the same time. Rename or delete {name} first. Nothing was changed"
        )));
    }
    for (name, saved) in wanted {
        // The files there would stay the old ones, and the next commit there would take the saved work out again.
        if let Some(folder) = in_use.get(name) {
            return Err(NotDone::OtherRecords(format!(
                "the branch {name} is checked out in {folder}, and the saved one is at another commit. Check out another \
                 branch there first, or remove that worktree. Nothing was changed"
            )));
        }
        changes.others.push(match local.get(name) {
            Some(at) => format!("update refs/heads/{name} {saved} {at}"),
            None => format!("create refs/heads/{name} {saved}"),
        });
    }
    Ok(changes)
}

/// Put `bytes` at `path`, whole or not at all.
fn write_record(repo: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let (part, file) = (repo.join(PART), repo.join(path));
    let write = || {
        fs::create_dir_all(file.parent().unwrap_or(repo))?;
        // A call that stopped can have left it. A new file, so nothing is written through a link.
        let _ = fs::remove_file(&part);
        fs::OpenOptions::new().write(true).create_new(true).open(&part)?.write_all(bytes)?;
        fs::rename(&part, &file)
    };
    write().map_err(|e| format!("{path}: {e}"))
}

/// The hash of each of these records on this computer. One that is the saved one without its processes counts as the saved one.
fn local_hashes(repo: &Path, paths: &[String], save: &Save) -> Result<BTreeMap<String, String>, String> {
    let mut local = hashes(repo, paths, false)?;
    for (path, hash) in &mut local {
        let as_restored = save.without_processes.get(path);
        if as_restored.is_some() && restored_op(repo, path).as_ref() == as_restored {
            hash.clone_from(&save.records[path]);
        }
    }
    Ok(local)
}

/// Why the restore of the save `half`, which stopped halfway, cannot go on now that the remote has `tip`, and how a person gives it up.
/// What it did already would stop the restore of the other records: the files that it wrote and the branches that it moved.
fn give_up_half(repo: &Path, half: &str, tip: &str, paths: &[String]) -> Result<NotDone, NotDone> {
    let save = read_save(repo, half)?;
    let on_remote = files_at(repo, tip, &["plan/"])?;
    let written = local_hashes(repo, paths, &save)?;
    let written = written.iter().filter(|(p, h)| save.records.get(*p) == Some(*h) && on_remote.get(*p) != Some(*h));
    let written: Vec<&str> = written.map(|(path, _)| path.as_str()).collect();
    let moved = local_branches(repo)?.into_iter();
    let moved = moved.filter(|(name, at)| save.branches.get(name) == Some(at) && !is_in(repo, at, tip));
    // Somebody else can have chosen the name, and a shell reads this.
    let moved: String = moved.map(|(name, _)| format!(" '{}'", name.replace('\'', "'\\''"))).collect();
    let first = match &written[..] {
        [] => String::new(),
        files => format!("first move these files, which it wrote, out of plan/: {}. Then ", files.join(", ")),
    };
    let branches = if moved.is_empty() { String::new() } else { format!("git branch -D{moved} && ") };
    Ok(NotDone::OtherRecords(format!(
        "getting back the save {half} stopped halfway, and the remote has other records now, which do not go on from it. Nothing was \
         changed. To give up that save, {first}run: {branches}git update-ref -d {HALF}"
    )))
}

/// Get the saved records and the local branches back. Not while a run goes on.
pub fn restore(repo: &Path) -> Result<Restored, NotDone> {
    let tip = remote_tip(repo)?;
    let last = last_save(repo, tip.as_deref())?;
    let half = read_ref(repo, HALF)?;
    if tip.is_some() && tip != last {
        // Without a filter, so a partial clone gets the files of the save too.
        let args = [&FETCH[..], &["--no-filter", REMOTE, BRANCH]].concat();
        over_network(repo, &args, b"", "fetch the saved records")?;
    }
    let paths = local_records(repo)?;
    let log = log_name();
    let log = paths.contains(&log).then(|| fs::read(repo.join(&log)).map_err(|e| format!("{log}: {e}"))).transpose()?;
    let sent = newest_sent(repo)?;
    let lost = match sent.as_ref().or(last.as_ref()) {
        Some(newest) => {
            lost_since(repo, newest, &paths.iter().map(String::as_str).collect(), log.as_deref())?.is_some()
        }
        None => false,
    };
    let is_on_remote = tip.is_some();
    // Whether the remote has nothing that this save does not go on from.
    let goes_on = |save: &String| tip.as_ref().is_none_or(|tip| is_in(repo, tip, save));
    // The newest records can be in a save that did not reach the remote. It goes on from the last save, also when that one is an
    // older save that arrived late and is not in its history.
    let from_sent = sent.clone().filter(|sent| {
        half.as_ref().map_or(lost, |half| half == sent) && (goes_on(sent) || last.as_ref().is_some_and(goes_on))
    });
    // The remote can be behind this computer, for example when somebody put the branch back, or the branch can be gone. The save
    // of a restore that stopped halfway comes first, because some of its files are here already.
    let on_this_computer = || {
        let of_last = last.clone().filter(|_| lost || is_on_remote);
        half.clone().filter(goes_on).or_else(|| of_last.filter(goes_on))
    };
    if let (Some(half), Some(tip), None) = (&half, &tip, &from_sent) {
        if !goes_on(half) {
            // With only the end of the saves, the remote could look as if it did not go on from this one.
            fetch_earlier_saves(repo, tip)?;
            if !is_in(repo, half, tip) {
                return Err(give_up_half(repo, half, tip, &paths)?);
            }
        }
    }
    // This computer has all records of its newest save, and maybe newer ones, but not all branches. Those come back alone, so the
    // newer records and the newer work on the other branches stay as they are.
    let newest = sent.as_ref().or(last.as_ref()).filter(|s| goes_on(s) || last.as_ref().is_some_and(goes_on));
    if let Some(newest) = newest.filter(|_| half.is_none() && !lost) {
        // One whose name a newer local branch took is not lost: somebody gave the work another name.
        let gone = || -> Result<BTreeMap<String, String>, String> {
            let mut gone = branches_gone(repo, newest)?;
            while let Some((_, name)) = local_in_the_way(repo, gone.keys(), &BTreeSet::new())? {
                let name = name.clone();
                gone.remove(&name);
            }
            Ok(gone)
        };
        if !gone()?.is_empty() {
            if is_on_remote {
                fetch_earlier_saves(repo, newest)?;
            }
            // This checks the list before one of its names is used.
            read_save(repo, newest)?;
            let create = |(name, at): (String, String)| format!("create refs/heads/{name} {at}");
            change_refs(repo, &gone()?.into_iter().map(create).collect::<Vec<_>>())?;
            return Ok(Restored::Restored);
        }
    }
    let Some(commit) = from_sent.clone().or_else(on_this_computer).or_else(|| tip.clone()) else {
        return Ok(Restored::NoBranch);
    };
    if half.is_none() && last.as_ref() == Some(&commit) && !lost {
        return Ok(Restored::NewestAlready);
    }
    if is_on_remote {
        fetch_earlier_saves(repo, &commit)?;
    }

    let save = read_save(repo, &commit)?;
    if from_sent.is_none() {
        // After this call, no reference holds these saves any more. So each of them must be in the history of the save that comes
        // back, or hold nothing else than that one.
        let drops = |own: &String| -> Result<bool, String> {
            if is_in(repo, own, &commit) {
                return Ok(false);
            }
            let differs = |(path, hash): (&String, &String)| save.records.get(path) != Some(hash);
            Ok((lost && files_at(repo, own, &["plan/"])?.iter().any(differs))
                || branches_gone(repo, own)?.values().any(|at| !is_in(repo, at, &commit)))
        };
        let give_up_sent = format!("git for-each-ref --format='delete %(refname)' {SENT} | git update-ref --stdin");
        let own_saves = [
            (sent, "did not reach the remote", give_up_sent),
            (last, "is not on the remote any more", format!("git update-ref -d {LAST}")),
        ];
        for (own, where_it_is, give_up) in own_saves {
            let Some(own) = own.filter(|own| *own != commit) else { continue };
            if drops(&own)? {
                return Err(NotDone::OtherRecords(format!(
                    "records or branches that this computer lost are only in its save {own}, which {where_it_is}, and the \
                     remote has other records now. Nothing was changed. To give up what is only in that save, run: {give_up}"
                )));
            }
        }
    }
    let local = local_hashes(repo, &paths, &save)?;
    let other: Vec<&String> = local.iter().filter(|(p, h)| save.records.get(*p) != Some(*h)).map(|(p, _)| p).collect();
    let unknown = other.iter().map(|path| (path.as_str(), local[*path].as_str())).collect();
    if let Some(path) = in_no_save(repo, &commit, unknown)? {
        let way_out = if lost {
            ". Other records of this computer are gone. To get those back, move this file out of plan/ first"
        } else {
            ""
        };
        return Err(NotDone::OtherRecords(format!(
            "{path} on this computer is not in the saved records, in no version of them. Nothing was changed{way_out}"
        )));
    }
    let BranchChanges { mut deletions, others } = branch_changes(repo, &save, &commit)?;
    let missing: Vec<_> = save.records.iter().filter(|(path, hash)| local.get(*path) != Some(*hash)).collect();
    let gone: Vec<_> = other.iter().filter(|path| !save.records.contains_key(**path)).collect();
    let finish = || match &from_sent {
        // The remote does not have this save. So the next one still goes on from the last save, and this one stays until then.
        Some(_) if read_ref(repo, HALF)?.is_some() => change_refs(repo, &[format!("delete {HALF}")]),
        Some(_) => Ok(()),
        None => remember(repo, &commit),
    };
    if deletions.is_empty() && others.is_empty() && missing.is_empty() && gone.is_empty() {
        finish()?;
        return Ok(Restored::NewestAlready);
    }

    // All files before the first change, because a partial clone may still have to download some.
    let bytes = saved_bytes(repo, &missing.iter().map(|(_, hash)| hash.as_str()).collect::<Vec<_>>())?;

    // The branches first, because the records name their commits. When this stops after the deletions, the next call does the rest.
    let deletes = !deletions.is_empty();
    deletions.push(format!("update {HALF} {commit}"));
    change_refs(repo, &deletions)?;
    if !others.is_empty() {
        change_refs(repo, &others)?;
    }
    if deletes {
        // Git can still know a worktree whose folder is gone, and it makes no new one in that place before it forgets the old one.
        git_bytes(repo, &["worktree", "prune"])?;
    }
    for ((path, _), bytes) in missing.iter().zip(&bytes) {
        match save.without_processes.get(*path) {
            Some(record) => {
                let text = serde_json::to_string_pretty(record).map_err(|e| format!("{path}: {e}"))?;
                write_record(repo, path, (text + "\n").as_bytes())?;
            }
            None => write_record(repo, path, bytes)?,
        }
    }
    // Each of these is in an earlier save, for example an answer that a run took since then.
    for path in gone {
        fs::remove_file(repo.join(path)).map_err(|e| format!("{path}: {e}"))?;
    }
    finish()?;
    Ok(Restored::Restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::start_again;
    use crate::own_writes::OwnWrites;
    use crate::worker::create_worktree;
    use serde_json::json;

    /// A project with one commit, a record and a remote.
    fn project(dir: &TempDir) -> std::path::PathBuf {
        let (repo, remote) = (dir.path().join("project"), dir.path().join("remote"));
        fs::create_dir_all(repo.join("plan/ops")).unwrap();
        let record =
            json!({ "operation": "op1", "kind": "k", "state": "Planned", "retries_left": 1, "blocks": 0, "phase": 0 });
        fs::write(repo.join("plan/ops/op1.json"), record.to_string()).unwrap();
        git_bytes(dir.path(), &["init", "-q", "--bare", "remote"]).unwrap();
        git_bytes(&repo, &["init", "-q"]).unwrap();
        git_bytes(&repo, &["remote", "add", REMOTE, remote.to_str().unwrap()]).unwrap();
        let commit = ["-c", "user.name=t", "-c", "user.email=t@invalid", "commit", "-q", "--allow-empty", "-m", "x"];
        git_bytes(&repo, &commit).unwrap();
        repo
    }

    fn step(state: &str, phase: u32) -> Value {
        json!({ "type": "event", "operation": "op1", "outcome": "stepped", "state": state, "phase": phase })
    }

    /// Restore the records on another computer.
    fn on_another_computer(dir: &TempDir) -> std::path::PathBuf {
        let (other, remote) = (dir.path().join("other"), dir.path().join("remote"));
        fs::create_dir(&other).unwrap();
        git_bytes(&other, &["init", "-q"]).unwrap();
        git_bytes(&other, &["remote", "add", REMOTE, remote.to_str().unwrap()]).unwrap();
        assert_eq!(restore(&other), Ok(Restored::Restored));
        other
    }

    #[test]
    fn a_save_while_a_task_takes_two_steps_has_a_record_that_fits_the_log() {
        let dir = TempDir::new("records-two-steps").unwrap();
        let repo = project(&dir);
        let mut writes = OwnWrites::open(&repo).unwrap();
        let mut record = crate::operation::load_record(&repo, "op1").unwrap().unwrap();
        let mut take = |state: &str, phase: u32| {
            writes.log(&step(state, phase)).unwrap();
            (record.state, record.phase) = (state.into(), phase);
            writes.store(&record).unwrap();
        };
        take("Blocked", 4);
        // The driver takes an answer and starts the session, after the save read the record.
        let mut calls = 0;
        let mut run = || {
            calls += 1;
            if calls == 1 {
                take("Ready", 5);
                take("Running", 6);
            }
        };
        assert_eq!(save_while(&repo, &mut run), Ok(Saved::Pushed));
        let other = on_another_computer(&dir);
        let record = crate::operation::load_record(&other, "op1").unwrap().unwrap();
        assert_eq!((record.state.as_str(), record.phase), ("Running", 6));
        assert_eq!(check_record(&other, &record), Ok(()));
    }

    #[test]
    fn a_save_while_a_unit_moves_on_has_no_branch_that_is_ahead_of_the_log() {
        // The driver writes at the first or at the second of the two moments between the reads.
        for moment in [1, 2] {
            let dir = TempDir::new("records-unit-moves").unwrap();
            let repo = project(&dir);
            let first = git_line(&repo, &["rev-parse", "HEAD"]).unwrap();
            let who = ["-c", "user.name=t", "-c", "user.email=t@invalid"];
            let args = [&who[..], &["commit-tree", "HEAD^{tree}", "-p", &first, "-m", "x"]].concat();
            let second = git_line(&repo, &args).unwrap();
            let mut writes = OwnWrites::open(&repo).unwrap();
            let mut store_unit = |commit: &str| {
                let at = json!({
                    "stage": "Code", "text": 1, "approved": false, "rounds_left": 1, "send_backs_left": 1
                });
                let state = json!({
                    "loop": at, "start": first, "commit": commit, "step": 1, "reasons": [], "not_reviewed": []
                });
                writes.log(&json!({ "type": "unit", "unit": "u", "state": state })).unwrap();
                git_bytes(&repo, &["branch", "-f", "pdd/unit/u", commit]).unwrap();
            };
            store_unit(&first);
            let mut calls = 0;
            let mut run = || {
                calls += 1;
                if calls == moment {
                    store_unit(&second);
                }
            };
            assert_eq!(save_while(&repo, &mut run), Ok(Saved::Pushed));
            let other = on_another_computer(&dir);
            let at = git_line(&other, &["rev-parse", "pdd/unit/u"]).unwrap();
            let in_log = &unit_states(&other).unwrap()["u"].commit;
            assert!(is_in(&other, &at, in_log), "the branch is at {at}, and the log names {in_log}");
        }
    }

    #[test]
    fn a_save_ends_when_the_log_never_stops() {
        let dir = TempDir::new("records-busy").unwrap();
        let repo = project(&dir);
        let mut writes = OwnWrites::open(&repo).unwrap();
        let end = save_while(&repo, &mut || writes.log(&json!({ "text": "more" })).unwrap());
        assert!(matches!(&end, Err(NotDone::Failed(why)) if why.contains("Save again")), "{end:?}");
        assert_eq!(remote_tip(&repo), Ok(None));
    }

    #[test]
    fn a_task_that_starts_again_can_make_its_branch_after_a_restore() {
        let dir = TempDir::new("records-again").unwrap();
        let repo = project(&dir);
        let head = git_line(&repo, &["rev-parse", "HEAD"]).unwrap();
        let work = create_worktree(&repo, "op1", 1, &head).unwrap();
        let mut record: OpRecord = serde_json::from_value(json!({
            "operation": "op1", "kind": "k", "state": "Running", "retries_left": 1, "blocks": 0, "phase": 1,
            "worktree": work, "base": head,
        }))
        .unwrap();
        let mut writes = OwnWrites::open(&repo).unwrap();
        writes.log(&step("Running", 1)).unwrap();
        writes.store(&record).unwrap();
        assert_eq!(save(&repo), Ok(Saved::Pushed));
        start_again(&mut writes, &mut record).unwrap();
        assert_eq!(restore(&repo), Ok(Restored::NewestAlready));
        create_worktree(&repo, "op1", 1, &head).unwrap();
    }

    #[test]
    fn a_save_changes_nothing_that_the_driver_watches() {
        let dir = TempDir::new("records-test").unwrap();
        let repo = project(&dir);
        git_bytes(&repo, &["branch", "pdd/op1/1"]).unwrap();
        let mut writes = OwnWrites::open(&repo).unwrap();
        assert_eq!(save(&repo), Ok(Saved::Pushed));
        assert_eq!(writes.changed_by_others(), Ok(None));
    }
}
