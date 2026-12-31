//! The plan, and what each operation waits for (proposal 0011, sections 1 and 2; decision 0010).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE): it reads the operation files and asks git what is merged. The
//! core decides whether the plan is accepted, whether every predecessor is finished, and whether there is free capacity
//! (`pdd_core::ready::decide`, PROVEN ON CODE). The words that explain a wait come from the same checks.

use crate::changes::entry_parts;
use crate::config::{read_operation, Operation};
use crate::git::{entry_type, git, git_bytes, git_line};
use crate::operation::{state_of, OpRecord};
use crate::repair::{add_repairs, is_above};
use crate::unit_state::{is_unit_merged, unit_ids};
use pdd_core::facts::decide::ExecAllowedOutput;
use pdd_core::machine::spec::OpState;
use pdd_core::ready::decide::{
    free_capacity, operations_conflict, plan_accepted, predecessors_done, ExecOperationFiles, ExecOperationStatus,
    ExecPlannedOperation,
};
use pdd_core::ready::spec::OperationState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The records of all operations that ran, by name.
pub(crate) type Records = BTreeMap<String, OpRecord>;

/// The files that an operation holds, as its operation file names them (decision 0010: "it keeps the old files and gets
/// the new ones later").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

impl Files {
    pub(crate) fn of(op: &Operation) -> Files {
        Files { inputs: op.inputs.clone(), outputs: op.outputs.clone() }
    }

    /// These files and the ones that `held` has.
    pub(crate) fn and(mut self, held: Option<&Files>) -> Files {
        for (mine, old) in held.into_iter().flat_map(|h| [(true, &h.inputs), (false, &h.outputs)]) {
            let list = if mine { &mut self.inputs } else { &mut self.outputs };
            for entry in old {
                if !list.contains(entry) {
                    list.push(entry.clone());
                }
            }
        }
        self
    }

    /// The core's view. The kind of an entry does not matter to it.
    pub(crate) fn exec(&self, name: &str) -> Result<ExecOperationFiles, String> {
        let list = |entries: &[String]| -> Result<Vec<ExecAllowedOutput>, String> {
            entries.iter().map(|e| entry_parts(e).map(ExecAllowedOutput::Directory)).collect()
        };
        Ok(ExecOperationFiles { name: bytes(name), inputs: list(&self.inputs)?, outputs: list(&self.outputs)? })
    }
}

fn bytes(name: &str) -> Vec<u8> {
    name.as_bytes().to_vec()
}

/// Every operation of one commit, each one after its predecessors.
#[derive(Debug)]
pub struct Plan {
    pub commit: String,
    pub operations: Vec<Operation>,
}

impl Plan {
    pub(crate) fn get(&self, name: &str) -> Option<&Operation> {
        self.operations.iter().find(|o| o.id == name)
    }
}

/// Read every `plan/operations/*.toml` of the commit `HEAD` of the main checkout, and add each accepted repair that this commit does
/// not have yet. The working tree does not count, so a session cannot write its own task: a task becomes real only when someone
/// commits it on the base branch, or when the core accepts it in a repair.
pub fn read_plan(repo: &Path) -> Result<Plan, String> {
    let commit = git_line(repo, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    let list = git_bytes(repo, &["ls-tree", "-z", "--name-only", &commit, "--", "plan/operations/"])?;
    let mut operations = Vec::new();
    let mut problems = Vec::new();
    for path in list.split(|b| *b == 0).filter(|p| p.ends_with(b".toml")) {
        let path = std::str::from_utf8(path).map_err(|_| "a file name in plan/operations is not UTF-8")?;
        if entry_type(repo, &commit, path)?.as_deref() != Some("blob") {
            continue;
        }
        let text = git_bytes(repo, &["show", &format!("{commit}:{path}")])?;
        match read_operation(Path::new(path), &String::from_utf8_lossy(&text)) {
            Ok(op) => operations.push(op),
            Err(ps) => problems.extend(ps.into_iter().map(|p| format!("{}: {}", p.file, p.reason))),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    add_repairs(repo, &commit, &mut operations)?;
    Ok(Plan { commit, operations: in_order(operations)? })
}

/// Put each operation after its predecessors. When the plan has no such order, say which operations have no place and why.
/// The core checks the order: a mistake here refuses a good plan, and never accepts a bad one.
pub(crate) fn in_order(mut left: Vec<Operation>) -> Result<Vec<Operation>, String> {
    left.sort_by(|a, b| a.id.cmp(&b.id));
    let known: BTreeSet<String> = left.iter().map(|o| o.id.clone()).collect();
    let mut placed = BTreeSet::new();
    let mut order = Vec::new();
    while let Some(i) = left.iter().position(|o| o.after.iter().all(|p| placed.contains(p))) {
        let op = left.remove(i);
        placed.insert(op.id.clone());
        order.push(op);
    }
    let why = |o: &Operation| match o.after.iter().find(|p| !known.contains(*p)) {
        Some(p) => format!("'{}' waits for '{p}', which is not in the plan", o.id),
        None => {
            let waits: Vec<&str> = o.after.iter().filter(|p| !placed.contains(*p)).map(String::as_str).collect();
            format!("'{}' is in or behind a circle: it waits for {}", o.id, waits.join(", "))
        }
    };
    if !left.is_empty() {
        let reasons: Vec<String> = left.iter().map(why).collect();
        return Err(format!("the plan has no order in which it can run: {}", reasons.join("; ")));
    }
    let exec = order
        .iter()
        .map(|o| ExecPlannedOperation { name: bytes(&o.id), predecessors: o.after.iter().map(|p| bytes(p)).collect() })
        .collect();
    if !plan_accepted(&exec) {
        return Err("the core refuses the plan".into());
    }
    Ok(order)
}

/// Whether `commit` is in the history of `base`. An error of git counts as no.
pub(crate) fn is_in(repo: &Path, commit: &str, base: &str) -> bool {
    let run = git(repo).args(["merge-base", "--is-ancestor", commit, base]).output();
    run.is_ok_and(|o| o.status.success())
}

/// Whether the commit with which the operation became Done is in `base`. While an operation is Done, `last_commit` is that
/// commit.
pub(crate) fn is_merged(repo: &Path, record: &OpRecord, base: &str) -> bool {
    record.state == "Done" && record.last_commit.as_ref().is_some_and(|c| is_in(repo, c, base))
}

fn core_state(name: &str) -> OperationState {
    match state_of(name) {
        Some(OpState::Ready) => OperationState::Ready,
        Some(OpState::Running) => OperationState::Running,
        Some(OpState::Gating) => OperationState::Gating,
        Some(OpState::Blocked) => OperationState::Blocked,
        Some(OpState::Done) => OperationState::Done,
        Some(OpState::Cancelled) => OperationState::Cancelled,
        // An operation with no record has not started.
        Some(OpState::Planned) | None => OperationState::Planned,
    }
}

/// The fact "All predecessors Done", for a worktree that starts from `base`.
pub(crate) fn all_finished(repo: &Path, plan: &Plan, records: &Records, op: &Operation, base: &str) -> bool {
    let status = |o: &Operation| {
        let record = records.get(&o.id);
        ExecOperationStatus {
            name: bytes(&o.id),
            state: core_state(record.map_or("Planned", |r| r.state.as_str())),
            commit_in_base: record.is_some_and(|r| is_merged(repo, r, base)),
        }
    };
    // The state of a unit that nobody can read counts as not finished.
    op.after_units.iter().all(|u| is_unit_merged(repo, u, base).unwrap_or(false))
        && predecessors_done(
            &op.after.iter().map(|p| bytes(p)).collect(),
            &plan.operations.iter().map(status).collect(),
        )
}

/// The operations that hold their files, seen from a worktree that starts from `base`. An operation holds them from its
/// first session until it is Cancelled, or Done and merged. It holds them too when its file is no longer in the plan. A stuck task holds them also while the tasks that repair
/// it run, and it does not stop those (duty G14).
///
/// A reopened operation reserves its files before its session starts. A reservation does not stop `asking` when `asking`
/// took or reserved its own files earlier: else the two could wait for each other.
fn holders<'a>(repo: &Path, records: &'a Records, base: &str, asking: &str) -> Vec<(&'a str, &'a Files)> {
    let mine = records.get(asking).filter(|r| r.held.is_some());
    let is_later = |r: &OpRecord| r.reopened && mine.is_some_and(|m| m.held_since < r.held_since);
    // The steps of one unit come one after the other, on the same files.
    let unit = records.get(asking).and_then(|r| r.unit.as_ref());
    let is_other =
        |r: &OpRecord| (unit.is_none() || r.unit.as_ref() != unit) && !is_above(records, &r.operation, asking);
    let holds = |r: &OpRecord| is_other(r) && r.state != "Cancelled" && !is_merged(repo, r, base) && !is_later(r);
    let held = records.iter().filter_map(|(name, r)| r.held.as_ref().filter(|_| holds(r)).map(|h| (name.as_str(), h)));
    held.collect()
}

/// The fact "Free capacity", for one more session of the operation `name` that needs `files`.
pub(crate) fn has_room(
    repo: &Path,
    records: &Records,
    name: &str,
    files: &Files,
    running: u32,
    limit: u32,
    base: &str,
) -> Result<bool, String> {
    let held = holders(repo, records, base, name).into_iter().map(|(n, f)| f.exec(n)).collect::<Result<_, _>>()?;
    Ok(free_capacity(&files.exec(name)?, running, limit, &held))
}

/// One reason why an operation cannot start: another operation, and what about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wait {
    #[serde(rename = "for")]
    pub operation: String,
    pub why: String,
}

fn how_far(repo: &Path, records: &Records, name: &str, base: &str) -> String {
    match records.get(name) {
        None => "has not started".into(),
        Some(r) if r.state == "Done" && !is_merged(repo, r, base) => "is Done and waits for your merge".into(),
        Some(r) if r.state == "Blocked" => "is Blocked and waits for your answer".into(),
        Some(r) if r.state == "Planned" && r.phase > 0 => "was reopened, and its new version is not merged".into(),
        Some(r) if r.state == "Planned" || (r.state == "Ready" && r.held.is_none()) => "has not started".into(),
        // Nothing runs when the driver explains a wait.
        Some(r) if r.state == "Running" || r.state == "Gating" => "was interrupted: run it again".into(),
        Some(r) if r.state == "Ready" => "is Ready and does not run now".into(),
        Some(r) => format!("is {}", r.state),
    }
}

/// How far each task and unit is, for a planner that looks for work to wait for.
pub(crate) fn how_far_each_is(repo: &Path, plan: &Plan, records: &Records, stuck: &str) -> Result<String, String> {
    let finished = "is finished and merged";
    let mut lines = Vec::new();
    for op in plan.operations.iter().filter(|o| o.id != stuck) {
        let far = match records.get(&op.id) {
            Some(r) if is_merged(repo, r, &plan.commit) => finished.into(),
            // This is during a run, so a session can work on it.
            Some(r) if matches!(r.state.as_str(), "Ready" | "Running" | "Gating") && r.held.is_some() => {
                "is in work".into()
            }
            _ => how_far(repo, records, &op.id, &plan.commit),
        };
        lines.push(format!("- the task `{}` {far}", op.id));
    }
    for id in unit_ids(repo, &plan.commit)? {
        let far = if is_unit_merged(repo, &id, &plan.commit)? { finished } else { "is not finished" };
        lines.push(format!("- the unit `{id}` {far}"));
    }
    Ok(lines.join("\n"))
}

/// The first two entries, one of each operation, that conflict, in plain words.
fn shared_file(name: &str, mine: &Files, other: &str, theirs: &Files) -> Result<String, String> {
    let one = |inputs: &[&String], outputs: &[&String]| Files {
        inputs: inputs.iter().map(|s| s.to_string()).collect(),
        outputs: outputs.iter().map(|s| s.to_string()).collect(),
    };
    let kinds = [
        ("may change", "may change", &mine.outputs, &theirs.outputs),
        ("reads", "may change", &mine.inputs, &theirs.outputs),
        ("may change", "reads", &mine.outputs, &theirs.inputs),
    ];
    for (does, they_do, a, b) in kinds {
        for (x, y) in a.iter().flat_map(|x| b.iter().map(move |y| (x, y))) {
            let first = if does == "reads" { one(&[x], &[]) } else { one(&[], &[x]) };
            let second = if they_do == "reads" { one(&[y], &[]) } else { one(&[], &[y]) };
            if operations_conflict(&first.exec(name)?, &second.exec(other)?) {
                return Ok(format!("it {they_do} {y}, and this one {does} {x}"));
            }
        }
    }
    Ok("they need the same file".into())
}

/// Everything that `op` waits for before it can start from the base branch, except a free place under the limit of
/// sessions.
pub(crate) fn waits_for(repo: &Path, plan: &Plan, records: &Records, op: &Operation) -> Result<Vec<Wait>, String> {
    let base = &plan.commit;
    let mut waits = Vec::new();
    for name in op.after.iter().collect::<BTreeSet<_>>() {
        let only = Operation { after: vec![name.clone()], after_units: vec![], ..op.clone() };
        if !all_finished(repo, plan, records, &only, base) {
            waits.push(Wait { operation: name.clone(), why: format!("it {}", how_far(repo, records, name, base)) });
        }
    }
    for name in &op.after_units {
        if !is_unit_merged(repo, name, base)? {
            waits.push(Wait { operation: name.clone(), why: "it is a unit that is not finished and merged".into() });
        }
    }
    let files = Files::of(op).and(records.get(&op.id).and_then(|r| r.held.as_ref()));
    for (name, held) in holders(repo, records, base, &op.id) {
        if name != op.id && operations_conflict(&files.exec(&op.id)?, &held.exec(name)?) {
            let mut why =
                format!("{}; it {}", shared_file(&op.id, &files, name, held)?, how_far(repo, records, name, base));
            if plan.get(name).is_none() {
                why += ", and its file is no longer in the plan";
            }
            waits.push(Wait { operation: name.to_string(), why });
        }
    }
    Ok(waits)
}

/// Each circle of operations that wait for each other. Nothing in it can start until the owner changes one of them.
pub(crate) fn circles(waits: &BTreeMap<String, Vec<Wait>>) -> Vec<Vec<String>> {
    let reaches = |from: &str| {
        let mut seen = BTreeSet::new();
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            for w in waits.get(at).into_iter().flatten() {
                if seen.insert(w.operation.as_str()) {
                    next.push(&w.operation);
                }
            }
        }
        seen
    };
    let reach: BTreeMap<&str, BTreeSet<&str>> = waits.keys().map(|n| (n.as_str(), reaches(n))).collect();
    let mut found: BTreeSet<Vec<String>> = BTreeSet::new();
    for (name, seen) in &reach {
        if seen.contains(name) {
            let both = reach.iter().filter(|(other, back)| seen.contains(*other) && back.contains(name));
            found.insert(both.map(|(other, _)| other.to_string()).collect());
        }
    }
    found.into_iter().collect()
}
