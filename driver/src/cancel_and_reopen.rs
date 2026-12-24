//! The owner cancels an operation, or reopens one that is Done (decision 0010).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides each step: "A repair removes the node" and
//! "An upstream statement reopens" (`pdd_core::machine`, PROVEN ON CODE). This file finds the other operations that the
//! change reaches, and changes nothing until the owner names all of them, because Cancelled is final and a reopen throws
//! work away. Both commands take `plan/lock`, so no driver runs at that time.
//!
//! The operations at the end of the plan change first and the one that the owner chose changes last. So after a crash in
//! the middle, the same command finishes the change.

use crate::answer::{settles, Answer, OwnerRules};
use crate::operation::{
    check_log, deliver, now, reserve, start_again, valid_operation, Lock, OpRecord, Stepped, NO_FACTS,
};
use crate::own_writes::OwnWrites;
use crate::run::{fill_in_held_files, load_records, stop_old_processes};
use crate::waits::{all_finished, is_merged, read_plan, Plan, Records};
use pdd_core::machine::spec::{Event, Facts};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The operations that a command reaches, in the order of the plan. The operation that the owner chose is one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// They drop their work and start again, each after the new version of what it waits for is merged.
    pub reopened: Vec<String>,
    /// They are Cancelled, which is final.
    pub cancelled: Vec<String>,
}

/// How a command ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Made(Reach),
    /// Nothing changed: the owner did not name exactly these operations.
    MustName(Reach),
}

struct Stored {
    repo: PathBuf,
    plan: Plan,
    records: Records,
    writes: OwnWrites,
    _lock: Lock,
}

impl Stored {
    fn open(repo: &Path) -> Result<Stored, String> {
        let repo = fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
        let plan = read_plan(&repo)?;
        fs::create_dir_all(repo.join("plan")).map_err(|e| e.to_string())?;
        let lock = Lock::take(&repo)?;
        check_log(&repo)?;
        let mut records = load_records(&repo)?;
        fill_in_held_files(&repo, &plan, &mut records)?;
        let mut writes = OwnWrites::open(&repo)?;
        stop_old_processes(&mut writes, &mut records)?;
        Ok(Stored { repo, plan, records, writes, _lock: lock })
    }

    fn state(&self, name: &str) -> &str {
        self.records.get(name).map_or("Planned", |r| r.state.as_str())
    }

    /// The names in the order of the plan. A name that left the plan comes first.
    fn in_order(&self, names: &BTreeSet<String>) -> Vec<String> {
        let gone = names.iter().filter(|n| self.plan.get(n).is_none()).cloned();
        let planned = self.plan.operations.iter().map(|o| o.id.clone()).filter(|n| names.contains(n));
        gone.chain(planned).collect()
    }

    /// Add to `cancelled` each unfinished operation that waits for one of them, and what waits for those. An operation of
    /// `reopened` is unfinished from now on. The plan has each operation after its predecessors, so one pass finds all.
    fn cancel_what_waits(&self, cancelled: &mut BTreeSet<String>, reopened: &BTreeSet<String>) {
        for op in &self.plan.operations {
            let open = match self.state(&op.id) {
                "Cancelled" => false,
                "Done" => reopened.contains(&op.id),
                _ => true,
            };
            if open && op.after.iter().any(|p| cancelled.contains(p)) {
                cancelled.insert(op.id.clone());
            }
        }
    }

    fn cancel_one(&mut self, name: &str) -> Result<(), String> {
        if !self.records.contains_key(name) {
            // It never ran, so it has no record yet. It never runs now, so its number of retries does not matter.
            let op = self.plan.get(name).ok_or_else(|| format!("no operation has the name '{name}'"))?;
            self.records.insert(name.into(), OpRecord::new(op, 0));
        }
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let phase = record.phase;
        step(&mut self.writes, record, phase, Event::RepairRemovesNode, NO_FACTS, "Cancelled")?;
        // Its branch stays in git, so finished work stays in the history.
        if let Some(worktree) = record.worktree.take() {
            let ours = self.repo.join(".pdd").join("work");
            if Path::new(&worktree).parent() == Some(ours.as_path()) && Path::new(&worktree).exists() {
                fs::remove_dir_all(&worktree).map_err(|e| format!("{worktree}: {e}"))?;
            }
        }
        record.held = None;
        self.writes.store(record)
    }

    /// Send one operation behind the reopened one back to the start.
    fn redo_one(&mut self, name: &str, target: &str) -> Result<(), String> {
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        start_again(&mut self.writes, record)?;
        record.findings.clear();
        record.no_reviewer = None;
        let phase = record.phase;
        match record.state.as_str() {
            "Done" => step(&mut self.writes, record, phase, Event::UpstreamStatementReopens, NO_FACTS, "Planned"),
            // It has not started its new attempt, so it only waits longer.
            "Planned" => self.writes.store(record),
            // The machine blocks an operation that is at work. The owner decided the answer to this block for every case, so
            // the driver writes it, and the core checks it like any other answer.
            _ => {
                step(&mut self.writes, record, phase, Event::UpstreamStatementReopens, NO_FACTS, "Blocked")?;
                let text = format!("'{target}' is reopened: start again when its new version is merged (decision 0010).");
                let answer = Answer { operation: name.into(), block: record.phase, text, findings: vec![] };
                let nobody = OwnerRules { today: Err("no deferral here".into()), max_deferral_days: None };
                let repair_valid = settles(record.phase, vec![], &answer, &nobody)?;
                self.writes.log(&json!({
                    "type": "answer", "operation": name, "phase": record.phase, "text": answer.text, "decisions": [],
                    "by": "driver", "time": now(),
                }))?;
                let (phase, facts) = (record.phase, Facts { repair_valid, ..NO_FACTS });
                step(&mut self.writes, record, phase, Event::AnswerOrRepairApplied, facts, "Ready")
            }
        }
    }
}

/// Hand one event to the core, which must lead to the state `to`.
fn step(
    writes: &mut OwnWrites,
    record: &mut OpRecord,
    phase: u32,
    event: Event,
    facts: Facts,
    to: &str,
) -> Result<(), String> {
    match deliver(writes, record, phase, event, facts)? {
        Stepped::Moved(_) if record.state == to => Ok(()),
        _ => Err(format!("the core did not make '{}' {to}: it is {}", record.operation, record.state)),
    }
}

fn target_of(names: &[String]) -> Result<&String, String> {
    match names.iter().find(|n| !valid_operation(n)) {
        Some(bad) => Err(format!("the operation id '{bad}' must be letters, digits, '-', '_' and '.' only")),
        None => names.first().ok_or_else(|| "name an operation".into()),
    }
}

fn names_all(names: &[String], reach: &Reach) -> bool {
    let named: BTreeSet<&String> = names.iter().collect();
    named == reach.reopened.iter().chain(&reach.cancelled).collect()
}

/// Cancel the first operation of `names`. The other names must be exactly the unfinished operations that wait for it,
/// directly or through others: they are cancelled too. An operation that is Done stays as it is, and so does what waits
/// for it.
pub fn cancel(repo: &Path, names: &[String]) -> Result<Change, String> {
    let target = target_of(names)?;
    let mut all = Stored::open(repo)?;
    match all.records.get(target) {
        None if all.plan.get(target).is_none() => return Err(format!("no operation has the name '{target}'")),
        Some(r) if r.state == "Cancelled" => return Err(format!("'{target}' is Cancelled already")),
        Some(r) if is_merged(&all.repo, r, &all.plan.commit) => {
            return Err(format!("'{target}' is merged, so there is nothing to cancel; you can reopen it"));
        }
        _ => {}
    }
    let mut cancelled = BTreeSet::from([target.clone()]);
    all.cancel_what_waits(&mut cancelled, &BTreeSet::new());
    let reach = Reach { reopened: vec![], cancelled: all.in_order(&cancelled) };
    if !names_all(names, &reach) {
        return Ok(Change::MustName(reach));
    }
    for name in reach.cancelled.iter().rev().filter(|n| *n != target).chain([target]) {
        all.cancel_one(name)?;
    }
    Ok(Change::Made(reach))
}

/// Reopen the first operation of `names`, which must be Done, for the reason `why`. Its next session gets the reason.
///
/// When its work is merged, it starts from the base branch and reserves its files. Else it goes on with its branch. Each
/// operation behind it that has work drops it. One of those that also waits for a Cancelled operation can never start
/// again, so it is cancelled, with what waits for it. The other names must be exactly these operations.
pub fn reopen(repo: &Path, names: &[String], why: &str) -> Result<Change, String> {
    let target = target_of(names)?;
    if why.trim().is_empty() {
        return Err("say why: the next session reads the reason".into());
    }
    let mut all = Stored::open(repo)?;
    let op = all.plan.get(target).cloned().ok_or_else(|| format!("plan/operations/{target}.toml is not in the commit HEAD"))?;
    if all.state(target) != "Done" {
        return Err(format!("'{target}' is {}, and only an operation that is Done can reopen", all.state(target)));
    }
    let was_cancelled = |n: &String| all.state(n) == "Cancelled";
    if let Some(p) = op.after.iter().find(|p| was_cancelled(p)) {
        return Err(format!("'{target}' waits for '{p}', which is Cancelled: change its operation file first"));
    }
    let mut behind = BTreeSet::from([target.clone()]);
    for o in &all.plan.operations {
        if o.after.iter().any(|p| behind.contains(p)) {
            behind.insert(o.id.clone());
        }
    }
    let has_work = |n: &String| {
        all.records.get(n).is_some_and(|r| match r.state.as_str() {
            "Cancelled" => false,
            "Done" | "Running" | "Gating" | "Blocked" => true,
            _ => r.base.is_some() || r.held.is_some(),
        })
    };
    let mut reopened: BTreeSet<String> = behind.into_iter().filter(has_work).collect();
    let waits_for_cancelled = |o: &&crate::config::Operation| reopened.contains(&o.id) && o.after.iter().any(was_cancelled);
    let mut cancelled: BTreeSet<String> =
        all.plan.operations.iter().filter(waits_for_cancelled).map(|o| o.id.clone()).collect();
    all.cancel_what_waits(&mut cancelled, &reopened);
    reopened.retain(|n| !cancelled.contains(n));
    let reach = Reach { reopened: all.in_order(&reopened), cancelled: all.in_order(&cancelled) };
    if !names_all(names, &reach) {
        return Ok(Change::MustName(reach));
    }
    for name in reach.cancelled.iter().rev() {
        all.cancel_one(name)?;
    }
    for name in reach.reopened.iter().rev().filter(|n| *n != target) {
        all.redo_one(name, target)?;
    }

    let head = all.plan.commit.clone();
    let may_reserve = all_finished(&all.repo, &all.plan, &all.records, &op, &head);
    let record = all.records.get_mut(target).ok_or("the operation has no record")?;
    let merged = is_merged(&all.repo, record, &head);
    let phase = record.phase;
    all.writes.log(&json!({
        "type": "reopen", "operation": target, "phase": phase, "why": why, "merged": merged, "time": now(),
    }))?;
    // One write of the record has all of this, together with the new state: a crash before it leaves the operation Done.
    record.answer = Some(format!("The owner reopened this operation. The reason: {why}"));
    record.failure_log = None;
    record.findings.clear();
    record.no_reviewer = None;
    if merged {
        record.reopened = true;
        record.forget_work();
    }
    step(&mut all.writes, record, phase, Event::UpstreamStatementReopens, NO_FACTS, "Planned")?;
    if merged && may_reserve {
        reserve(&mut all.writes, record, &op)?;
    }
    Ok(Change::Made(reach))
}
