//! Postponed problems (proposal 0023, section 5): a finding that the owner defers becomes a task with a date.
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether an answer may defer a finding
//! (`pdd_core::facts::decide::repair_valid`, PROVEN ON CODE).
//!
//! The driver writes the task file on the branch of the work that the finding is about. So the task is in the plan as soon as the
//! owner merges that work, and never before. A session cannot write it: the driver puts its own text over whatever is there.
//!
//! An operation file with a `due` date is an open problem. The work that solves it takes the date and the reason out of the
//! file, in the same branch. So the files of a commit say which problems are open, and CI needs nothing else to know it.

use crate::answer::{day_number, OwnerRules};
use crate::config::{read_operation, Operation};
use crate::git::entry_type;
use crate::operation::OpRecord;
use crate::pull_request::plain;
use crate::repair::new_tasks;
use crate::unit_branch::commit_with_files;
use crate::unit_state::file_text;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// From this many days before its date, a postponed problem goes before other new work (decision 0015).
const DAYS_BEFORE: u32 = 7;

/// A finding that the owner deferred. The driver keeps it in the record until its file is in the base branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Postponed {
    /// The id of the new task.
    pub id: String,
    pub finding: String,
    pub reason: String,
    pub due: String,
    /// The tasks that must be finished first.
    #[serde(default)]
    pub after: Vec<String>,
}

pub(crate) fn path_of(id: &str) -> String {
    format!("plan/operations/{id}.toml")
}

/// An id for the next postponed problem of `operation` that neither the plan nor the record has.
pub(crate) fn new_id(repo: &Path, operation: &str, there: &[Postponed]) -> Result<String, String> {
    // A problem of a postponed problem gets the next number, and not a longer name each time.
    let is_number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let first = operation.rsplit_once("-later-").filter(|(_, n)| is_number(n)).map_or(operation, |(first, _)| first);
    for n in 1.. {
        let id = format!("{first}-later-{n}");
        if !there.iter().any(|p| p.id == id) && entry_type(repo, "HEAD", &path_of(&id))?.is_none() {
            return Ok(id);
        }
    }
    Err("no number is left".into())
}

/// The task file of a postponed problem. The fix may change what the work itself could change.
fn task_file(op: &Operation, p: &Postponed) -> Result<String, String> {
    #[derive(Serialize)]
    struct File<'a> {
        id: &'a str,
        kind: &'a str,
        position: &'a str,
        due: &'a str,
        reason: &'a str,
        repairs: &'a str,
        task: String,
        inputs: &'a [String],
        outputs: &'a [String],
        after: &'a [String],
    }
    let task = format!(
        "A reviewer found this problem in the work of the task {}, and the owner postponed it. Solve it now. When it is solved \
         already, change nothing, and say so in your notes.\n\nThe problem: {}\n",
        op.id,
        p.finding.trim()
    );
    let (id, due, reason) = (&p.id, &p.due, &p.reason);
    let file = File {
        id,
        kind: &op.kind,
        position: &op.position,
        due,
        reason,
        repairs: &op.id,
        task,
        inputs: &op.inputs,
        outputs: &op.outputs,
        after: &p.after,
    };
    let text = toml::to_string_pretty(&file).map_err(|e| e.to_string())?;
    // A file that nobody can read would stop every later run.
    let path = path_of(&p.id);
    read_operation(Path::new(&path), &text).map_err(|ps| format!("{path}: {}", ps[0].reason))?;
    Ok(format!("# pdd wrote this task, because the owner postponed a problem. \n# The problem is open while the line `due` is here. The work that solves it takes that line out.\n{text}"))
}

/// The text of an operation file without its date and its reason. Every other line stays when that is possible.
fn without_date(path: &str, text: &str) -> Result<String, String> {
    let mut wanted: toml::Table = text.parse().map_err(|e| format!("{path}: {e}"))?;
    wanted.remove("due");
    wanted.remove("reason");
    let is_one = |line: &str| line.split_once('=').is_some_and(|(key, _)| matches!(key.trim(), "due" | "reason"));
    let left: String = text.split_inclusive('\n').filter(|l| !is_one(l)).collect();
    match left.parse::<toml::Table>() {
        Ok(same) if same == wanted => Ok(left),
        // For example, a reason of several lines.
        _ => toml::to_string_pretty(&wanted).map_err(|e| e.to_string()),
    }
}

/// The files that only the driver writes on the branch of this operation: a task for each problem that the owner postponed,
/// each task that repaired the plan for this one, and the operation's own file without its date, when the operation is such a task itself.
pub(crate) fn driver_files(
    repo: &Path,
    op: &Operation,
    record: &OpRecord,
    base: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut files = BTreeMap::new();
    if op.step.is_some() {
        return Ok(files);
    }
    for p in &record.postponed {
        // An earlier merge brought it, and since then it can have another date or none.
        if entry_type(repo, base, &path_of(&p.id))?.is_none() {
            files.insert(path_of(&p.id), task_file(op, p)?);
        }
    }
    for new in new_tasks(record) {
        files.insert(path_of(&new.id), new.text.clone());
    }
    if op.due.is_some() {
        let own = path_of(&op.id);
        if let Some(text) = file_text(repo, base, &own)? {
            files.insert(own.clone(), without_date(&own, &text)?);
        }
    }
    Ok(files)
}

/// Commit the files of the driver on top of the work of a session. Returns the new commit, or `commit` when they are there.
pub(crate) fn commit_driver_files(
    repo: &Path,
    op: &str,
    commit: &str,
    files: &BTreeMap<String, String>,
) -> Result<String, String> {
    if files.is_empty() {
        return Ok(commit.into());
    }
    commit_with_files(repo, commit, files, &format!("pdd: the new task files of {op}"))
}

/// Why the owner cannot postpone a problem until these tasks are finished.
pub(crate) fn wrong_after(operation: &str, after: &[String], known: impl Fn(&str) -> Option<bool>) -> Vec<String> {
    let why = |name: &String| match known(name) {
        _ if name == operation => {
            Some(format!("a problem of '{name}' waits for '{name}' anyway: name another task, or none"))
        }
        None => Some(format!("the plan has no task '{name}' that a postponed problem could wait for")),
        Some(false) => {
            Some(format!("the task '{name}' is cancelled, so a problem that waits for it would never start"))
        }
        Some(true) => None,
    };
    after.iter().filter_map(why).collect()
}

fn covers(entry: &str, path: &str) -> bool {
    let entry = entry.trim_end_matches('/');
    path == entry || path.strip_prefix(entry).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether two lists of paths have a file in common.
pub(crate) fn share(a: &[String], b: &[String]) -> bool {
    a.iter().any(|x| b.iter().any(|y| covers(x, y) || covers(y, x)))
}

/// The open problems of the plan that share a file with `outputs`: the problems of the same area.
pub(crate) fn open_near<'a>(operations: &'a [Operation], outputs: &[String]) -> Vec<&'a Operation> {
    operations.iter().filter(|o| o.due.is_some() && share(&o.outputs, outputs)).collect()
}

/// When a postponed problem that did not start yet takes its turn. `None` for other work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    /// Before other new work: its date is near, or its area has too many open problems.
    First,
    /// When a session is free and no other work can start.
    Last,
}

pub(crate) fn turn(op: &Operation, operations: &[Operation], today: u32, most: Option<u32>) -> Option<Turn> {
    let due = day_number(op.due.as_ref()?).ok()?;
    let is_near = due <= today.saturating_add(DAYS_BEFORE);
    let too_many = most.is_some_and(|most| open_near(operations, &op.outputs).len() > most as usize);
    Some(if is_near || too_many { Turn::First } else { Turn::Last })
}

/// The operation files of one version of the project, by id, and each one that pdd cannot read, with the reason.
#[derive(Debug, Default)]
pub struct Tasks {
    read: BTreeMap<String, Operation>,
    bad: BTreeMap<String, String>,
}

impl Tasks {
    /// Read `plan/operations/` of the project in the directory `root`.
    pub fn read(root: &Path) -> Tasks {
        let mut tasks = Tasks::default();
        let files = fs::read_dir(root.join("plan/operations")).into_iter().flatten().flatten().map(|e| e.path());
        for path in files.filter(|p| p.extension().is_some_and(|x| x == "toml")) {
            let id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let read = fs::read_to_string(&path).map_err(|e| e.to_string());
            match read.and_then(|t| read_operation(&path, &t).map_err(|p| p[0].reason.clone())) {
                Ok(op) => drop(tasks.read.insert(id, op)),
                Err(why) => drop(tasks.bad.insert(id, why)),
            }
        }
        tasks
    }

    fn open(&self) -> impl Iterator<Item = (&String, &Operation, &String)> {
        self.read.iter().filter_map(|(id, op)| op.due.as_ref().map(|due| (id, op, due)))
    }
}

/// What the check "nothing is late" says about a change.
#[derive(Debug, PartialEq, Eq)]
pub struct Late {
    /// "pass", "fail" or "unknown".
    pub result: &'static str,
    pub why: String,
    pub problems: Vec<String>,
    /// What the person who merges must know: each problem that the change opens, solves, moves or drops.
    pub notes: Vec<String>,
}

/// Whether a change of the files `changed` may be merged. A problem whose date is over stops it when it changes a file of that
/// problem (decision 0015). `old` counts, so a change cannot free itself by naming other files. `None` when no version has a
/// postponed problem.
///
/// The change that solves a late problem passes, also when another late problem has the same files: else two of them would stop
/// each other for ever. Nothing here can see whether a problem is solved, so a note tells the person who merges.
pub fn nothing_is_late(old: &Tasks, new: &Tasks, changed: &[String], owner: &OwnerRules) -> Option<Late> {
    let new_bad = new.bad.iter().filter(|(id, _)| !old.bad.contains_key(*id));
    let mut problems: Vec<String> =
        new_bad.map(|(id, why)| format!("pdd cannot read {}: {why}", path_of(id))).collect();
    if old.open().next().is_none() && new.open().next().is_none() && problems.is_empty() {
        return None;
    }
    let mut notes = Vec::new();
    let (mut late, mut solves_a_late_one) = (Vec::new(), false);
    let mut unknown = None;
    let mut today = || owner.today.clone().map_err(|why| unknown = Some(why)).ok();
    let is_over =
        |due: &str, today: Option<u32>| day_number(due).ok().zip(today).is_some_and(|(due, today)| due < today);
    for (id, was, due) in old.open() {
        let touches = share(&was.outputs, changed);
        let now = new.read.get(id);
        let text = plain(&shortened(&was.task));
        if now.and_then(|n| n.due.as_ref()).is_none() && !new.bad.contains_key(id) {
            solves_a_late_one |= touches && is_over(due, today());
            let nothing = if touches { "" } else { " It changes none of the files of that problem." };
            notes.push(match now {
                Some(_) => format!("**This change says that it solves the postponed problem {id}.** Read whether it does.{nothing} {text}"),
                None => format!("**This change removes the postponed problem {id}**, so nobody works on it any more. {text}"),
            });
            continue;
        }
        let now_due = now.and_then(|n| n.due.as_ref()).unwrap_or(due);
        if now_due != due {
            notes.push(format!("**This change gives the postponed problem {id} the date {now_due}**, and it was {due}. Your merge is your yes. {text}"));
        }
        if touches && is_over(now_due, today()) {
            late.push(format!(
                "{id} is late since {now_due}. Solve it with `pdd run {id}`, or give it another date: `due` in {}",
                path_of(id)
            ));
        }
    }
    for (id, now, due) in new.open() {
        let was = old.read.get(id).and_then(|o| o.due.as_ref());
        if was.is_none() {
            notes.push(format!(
                "**This change postpones a problem until {due}**, as the task {id}. {}",
                plain(&shortened(&now.task))
            ));
        }
        if was != Some(due) {
            match owner.first_and_last_due_day() {
                Ok((_, last)) if day_number(due).is_ok_and(|d| d > last) => {
                    let most = owner.max_deferral_days.unwrap_or(0);
                    problems.push(format!(
                        "the date {due} of {id} is more than {most} days from today, and pdd.toml allows no more"
                    ));
                }
                Ok(_) => {}
                Err(why) => problems.push(format!("{id} has a date: {why}")),
            }
        }
    }
    if solves_a_late_one {
        notes.extend(
            late.drain(..)
                .map(|l| format!("This change solves another late problem, so this one does not stop it: {l}")),
        );
    }
    problems.append(&mut late);
    let (result, why) = match (&unknown, problems.is_empty()) {
        (Some(why), _) => ("unknown", why.clone()),
        (None, true) => ("pass", "no late problem has a file of this change".into()),
        (None, false) => ("fail", "a problem of these files is late, or a date is wrong".into()),
    };
    Some(Late { result, why, problems, notes })
}

fn shortened(text: &str) -> String {
    let text = text.rsplit("The problem: ").next().unwrap_or(text).trim();
    match text.char_indices().nth(300) {
        Some((at, _)) => format!("{} …", &text[..at]),
        None => text.into(),
    }
}
