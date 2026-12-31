//! The owner cancels an operation, or reopens one that is Done (decision 0010).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides each step: "A repair removes the node" and
//! "An upstream statement reopens" (`pdd_core::machine`, PROVEN ON CODE). This file finds the other operations that the
//! change reaches, and changes nothing until the owner names all of them, because Cancelled is final and a reopen throws
//! work away. Both commands take `plan/lock`, so no driver runs at that time.
//!
//! The operations at the end of the plan change first and the one that the owner chose changes last. One write of the
//! record moves an operation and drops its work. So a crash in the middle leaves each operation as it was or changed, and
//! the same command finishes the change: it accepts the names of operations that have changed already.

use crate::answer::{settles, Answer, OwnerRules};
use crate::operation::{check_log, deliver, now, reserve, valid_operation, Lock, OpRecord, Stepped, NO_FACTS};
use crate::own_writes::OwnWrites;
use crate::repair::{all_new_below, forget_new_tasks, parent_of};
use crate::run::{fill_in_held_files, load_records, remove_worktrees_of_cancelled, stop_old_processes};
use crate::waits::{all_finished, is_merged, read_plan, Plan, Records};
use pdd_core::machine::spec::{Event, Facts};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The operations that a command reaches, in the order of the plan. The operation that the owner chose is one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// They drop their work and start again, each after the new version of what it waits for is merged.
    pub reopened: Vec<String>,
    /// They are Cancelled, which is final.
    pub cancelled: Vec<String>,
    /// Those of `reopened` that start again from the base branch. The other one goes on with its own branch.
    pub start_over: Vec<String>,
}

/// How a command ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    Made(Reach),
    /// Nothing changed: the owner did not name exactly these operations.
    MustName(Reach),
}

struct Stored {
    repo: std::path::PathBuf,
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
        remove_worktrees_of_cancelled(&mut writes, &mut records)?;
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
    /// `reopened` is unfinished from now on. One that waits only because a planner said so goes on without the wait. The plan has each operation after its predecessors, so one pass finds all.
    fn cancel_what_waits(&self, cancelled: &mut BTreeSet<String>, reopened: &BTreeSet<String>) {
        for op in &self.plan.operations {
            let open = match self.state(&op.id) {
                "Cancelled" => false,
                "Done" => reopened.contains(&op.id),
                _ => true,
            };
            if open && op.after.iter().any(|p| cancelled.contains(p) && !op.added_waits.contains(p)) {
                cancelled.insert(op.id.clone());
            }
        }
    }

    /// Add each unmerged operation that pdd added for one of these.
    fn cancel_what_was_added(&self, cancelled: &mut BTreeSet<String>) {
        let is_open = |n: &String| self.records.get(n).is_none_or(|r| !is_merged(&self.repo, r, &self.plan.commit));
        for name in cancelled.clone() {
            cancelled.extend(all_new_below(&self.records, &name).into_iter().filter(is_open));
        }
    }

    /// A part has no life of its own: the operation that it was added for would wait for it for ever.
    fn refuse_part(&self, name: &str) -> Result<(), String> {
        match parent_of(&self.records, name) {
            Some(p) if !is_merged(&self.repo, p, &self.plan.commit) => {
                Err(format!("pdd added '{name}' for '{}': cancel or reopen that one", p.operation))
            }
            _ => Ok(()),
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
        record.held = None;
        step(&mut self.writes, record, phase, Event::RepairRemovesNode, NO_FACTS, "Cancelled")
    }

    /// Send one operation behind the reopened one back to the start. Its worktrees and branches of earlier phases stay in
    /// git, like those of any other attempt.
    fn redo_one(&mut self, name: &str, target: &str) -> Result<(), String> {
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        self.writes.log(&json!({
            "type": "start-again", "operation": name, "phase": record.phase, "old_commit": record.last_commit,
            "why": format!("'{target}' is reopened"), "time": now(),
        }))?;
        let phase = record.phase;
        if !matches!(record.state.as_str(), "Done" | "Planned" | "Blocked") {
            // The machine blocks an operation that is at work. Its work goes with the next step.
            step(&mut self.writes, record, phase, Event::UpstreamStatementReopens, NO_FACTS, "Blocked")?;
        }
        let text =
            format!("'{target}' is reopened, so the earlier work was dropped: start again from its new version.");
        record.forget_work();
        forget_new_tasks(record);
        // The owner's last answer stays, because it may still hold. This tells the next session that it is about old work.
        record.failure_log = Some(text.clone());
        record.findings.clear();
        record.no_reviewer = None;
        let phase = record.phase;
        match record.state.as_str() {
            "Done" => step(&mut self.writes, record, phase, Event::UpstreamStatementReopens, NO_FACTS, "Planned"),
            // It has not started its new attempt, so it only waits longer.
            "Planned" => self.writes.store(record),
            _ => {
                // The owner decided the answer to this block for every case, so the driver writes it, and the core checks it
                // like any other answer.
                let answer = Answer { operation: name.into(), block: phase, text, findings: vec![] };
                let nobody = OwnerRules { today: Err("no deferral here".into()), max_deferral_days: None };
                let repair_valid = settles(phase, vec![], &answer, &nobody)?;
                self.writes.log(&json!({
                    "type": "answer", "operation": name, "phase": phase, "text": answer.text, "decisions": [],
                    "by": "driver", "time": now(),
                }))?;
                let facts = Facts { repair_valid, ..NO_FACTS };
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

/// Whether `names` has every operation of `reach`, and no other one except those with nothing to lose, `harmless`. After
/// a crash in the middle, that is what the finished part looks like.
fn names_all(names: &[String], reach: &Reach, harmless: impl Fn(&String) -> bool) -> bool {
    let named: BTreeSet<&String> = names.iter().collect();
    let reached: BTreeSet<&String> = reach.reopened.iter().chain(&reach.cancelled).collect();
    reached.is_subset(&named) && named.difference(&reached).all(|n| harmless(n))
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
    all.refuse_part(target)?;
    let mut cancelled = BTreeSet::from([target.clone()]);
    all.cancel_what_waits(&mut cancelled, &BTreeSet::new());
    all.cancel_what_was_added(&mut cancelled);
    let reach = Reach { reopened: vec![], cancelled: all.in_order(&cancelled), start_over: vec![] };
    if !names_all(names, &reach, |n| all.state(n) == "Cancelled") {
        return Ok(Change::MustName(reach));
    }
    for name in reach.cancelled.iter().rev().filter(|n| *n != target).chain([target]) {
        all.cancel_one(name)?;
    }
    remove_worktrees_of_cancelled(&mut all.writes, &mut all.records)?;
    Ok(Change::Made(reach))
}

/// Reopen the first operation of `names`, which must be Done, for the reason `why`. Its next session gets the reason.
///
/// When its work is merged, or when the plan now puts something before it that its branch does not have, it starts from the
/// base branch and reserves its files. Else it goes on with its branch. Each operation behind it that has work drops it. One of those that also waits for a Cancelled operation can never start
/// again, so it is cancelled, with what waits for it. The other names must be exactly these operations.
pub fn reopen(repo: &Path, names: &[String], why: &str) -> Result<Change, String> {
    let target = target_of(names)?;
    if why.trim().is_empty() {
        return Err("say why: the next session reads the reason".into());
    }
    let mut all = Stored::open(repo)?;
    let op = all
        .plan
        .get(target)
        .cloned()
        .ok_or_else(|| format!("plan/operations/{target}.toml is not in the commit HEAD"))?;
    if all.state(target) != "Done" {
        return Err(format!("'{target}' is {}, and only an operation that is Done can reopen", all.state(target)));
    }
    all.refuse_part(target)?;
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
    let mut reopened: BTreeSet<String> = behind.iter().filter(|n| has_work(n)).cloned().collect();
    let waits_for_cancelled =
        |o: &&crate::config::Operation| reopened.contains(&o.id) && o.after.iter().any(was_cancelled);
    let mut cancelled: BTreeSet<String> =
        all.plan.operations.iter().filter(waits_for_cancelled).map(|o| o.id.clone()).collect();
    all.cancel_what_waits(&mut cancelled, &reopened);
    reopened.retain(|n| !cancelled.contains(n));

    let head = all.plan.commit.clone();
    let record = &all.records[target];
    let merged = is_merged(&all.repo, record, &head);
    let has_all = |base: &String| all_finished(&all.repo, &all.plan, &all.records, &op, base);
    let starts_over = merged || !record.base.as_ref().is_some_and(has_all);
    let may_reserve = has_all(&head);
    // What pdd added for an operation that starts over stands on the old work.
    let mut of_old_work: BTreeSet<String> =
        reopened.iter().filter(|n| *n != target || (starts_over && !merged)).cloned().collect();
    let itself = of_old_work.clone();
    all.cancel_what_was_added(&mut of_old_work);
    cancelled.extend(of_old_work.difference(&itself).cloned());
    all.cancel_what_was_added(&mut cancelled);
    let mut start_over = all.in_order(&reopened);
    start_over.retain(|n| n != target || starts_over);
    let reach = Reach { reopened: all.in_order(&reopened), cancelled: all.in_order(&cancelled), start_over };
    let nothing_to_lose = |n: &String| all.state(n) == "Cancelled" || (behind.contains(n) && !has_work(n));
    if !names_all(names, &reach, nothing_to_lose) {
        return Ok(Change::MustName(reach));
    }
    for name in reach.cancelled.iter().rev() {
        all.cancel_one(name)?;
    }
    for name in reach.reopened.iter().rev().filter(|n| *n != target) {
        all.redo_one(name, target)?;
    }

    remove_worktrees_of_cancelled(&mut all.writes, &mut all.records)?;
    let record = all.records.get_mut(target).ok_or("the operation has no record")?;
    let phase = record.phase;
    all.writes.log(&json!({
        "type": "reopen", "operation": target, "phase": phase, "why": why, "merged": merged, "time": now(),
    }))?;
    // One write of the record has all of this, together with the new state: a crash before it leaves the operation Done.
    record.why_reopened = Some(why.into());
    record.answer = None;
    record.failure_log = None;
    record.findings.clear();
    record.no_reviewer = None;
    if starts_over {
        record.reopened = true;
        forget_new_tasks(record);
        record.forget_work();
    }
    step(&mut all.writes, record, phase, Event::UpstreamStatementReopens, NO_FACTS, "Planned")?;
    if starts_over && may_reserve {
        reserve(&mut all.writes, record, &op)?;
    }
    Ok(Change::Made(reach))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::TempDir;
    use crate::git::{git_bytes, git_line};
    use crate::own_writes::crash;

    fn git(repo: &Path, args: &[&str]) {
        let who = ["-c", "user.name=t", "-c", "user.email=t@invalid", "-c", "init.defaultBranch=main"];
        git_bytes(repo, &[&who[..], args].concat()).unwrap();
    }

    /// `a`, then `b` after it, then `c` after `b`. The record of each one is as `ends` says: "Done" is merged too,
    /// "Running" and "Blocked" have a base commit, a worktree and files, and "Planned" never ran.
    fn repo(ends: [&str; 3]) -> TempDir {
        let dir = TempDir::new("change").unwrap();
        let repo = &fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(repo.join("plan/operations")).unwrap();
        for (id, after) in [("a", ""), ("b", "\"a\""), ("c", "\"b\"")] {
            let text = format!(
                "id = \"{id}\"\nkind = \"code\"\nposition = \"implementer\"\ntask = \"x\"\ninputs = []\n\
                 outputs = [\"{id}.txt\"]\nafter = [{after}]\n"
            );
            fs::write(repo.join(format!("plan/operations/{id}.toml")), text).unwrap();
        }
        git(repo, &["init", "-q"]);
        git(repo, &["add", "-A"]);
        git(repo, &["commit", "-qm", "one"]);
        let base = git_line(repo, &["rev-parse", "HEAD"]).unwrap();
        git(repo, &["commit", "-qm", "two", "--allow-empty"]);
        let plan = read_plan(repo).unwrap();
        let mut writes = OwnWrites::open(repo).unwrap();
        for (op, end) in plan.operations.iter().zip(ends).filter(|(_, end)| *end != "Planned") {
            let mut r = OpRecord::new(op, 1);
            let yes = || Facts {
                all_predecessors_done: true,
                free_capacity: true,
                schema_valid: true,
                every_finding_disposed: true,
                ..NO_FACTS
            };
            step(&mut writes, &mut r, 0, Event::PredecessorFinished, yes(), "Ready").unwrap();
            let phase = r.phase;
            step(&mut writes, &mut r, phase, Event::SlotAssigned, yes(), "Running").unwrap();
            let work = repo.join(format!(".pdd/work/{}-{}", op.id, r.phase));
            git(repo, &["worktree", "add", "-q", "-b", &format!("pdd/{}/{}", op.id, r.phase), work.to_str().unwrap()]);
            (r.base, r.last_commit) = (Some(base.clone()), Some(plan.commit.clone()));
            (r.worktree, r.held_since) = (Some(work.display().to_string()), Some(1));
            r.held = Some(crate::waits::Files::of(op));
            // What an earlier review left.
            r.findings = vec![crate::operation::Finding { number: 1, text: "old".into() }];
            r.no_reviewer = Some("old".into());
            writes.store(&r).unwrap();
            let steps = match end {
                "Done" => vec![(Event::ResultFileWritten, "Gating"), (Event::AllGatesPass, "Done")],
                "Blocked" => vec![(Event::NeedInfo, "Blocked")],
                _ => vec![],
            };
            for (event, to) in steps {
                let phase = r.phase;
                step(&mut writes, &mut r, phase, event, yes(), to).unwrap();
            }
        }
        dir
    }

    /// Crash before each write of `change` in turn, and check that no record lies and that the same command goes on.
    fn crash_everywhere(
        ends: [&str; 3],
        change: impl Fn(&Path) -> Result<Change, String>,
        ended: impl Fn(&str) -> bool,
    ) {
        for writes in 0..100 {
            let dir = repo(ends);
            crash::after(Some(writes));
            let done = change(dir.path());
            crash::after(None);
            let records = load_records(dir.path()).unwrap();
            for r in records.values() {
                let at_work = matches!(r.state.as_str(), "Done" | "Running" | "Gating");
                assert!(!at_work || (r.base.is_some() && r.last_commit.is_some()), "{writes}: {r:?}");
                assert!(r.state != "Ready" || r.base.is_none(), "{writes}: {r:?}");
            }
            let a = records.get("a").map_or("Planned", |r| r.state.as_str());
            let is_through = |n: &str| records.get(n).is_none_or(|r| ended(&r.state) && r.held.is_none());
            assert!(!ended(a) || is_through("b"), "{writes}: a changes last");
            assert!(records.get("b").is_none_or(|r| !ended(&r.state)) || is_through("c"), "{writes}: c changes first");
            if done.is_ok() {
                assert!(ended(a) && writes > 3);
                let old = |r: &OpRecord| !r.findings.is_empty() || r.no_reviewer.is_some();
                assert!(!records.values().any(|r| r.state != "Cancelled" && old(r)), "the old review is gone");
                return;
            }
            if !ended(a) {
                let again = change(dir.path());
                assert!(matches!(again, Ok(Change::Made(_))), "{writes}: {again:?}");
                assert!(load_records(dir.path()).unwrap().values().all(|r| ended(&r.state)));
            }
        }
        panic!("the command never ends");
    }

    fn names() -> Vec<String> {
        ["a", "b", "c"].map(String::from).to_vec()
    }

    #[test]
    fn a_reopen_that_crashes_leaves_no_half_changed_operation_and_the_same_command_finishes_it() {
        for ends in [["Done", "Done", "Done"], ["Done", "Done", "Running"], ["Done", "Done", "Blocked"]] {
            crash_everywhere(ends, |r| reopen(r, &names(), "why"), |s| s == "Planned" || s == "Ready");
        }
    }

    #[test]
    fn the_log_says_that_the_driver_answered_the_block_of_an_operation_at_work() {
        let dir = repo(["Done", "Done", "Running"]);
        reopen(dir.path(), &names(), "why").unwrap();
        let log = crate::receipts::log_contents(&crate::operation::log_path(dir.path())).unwrap();
        let answers: Vec<_> = log.iter().filter(|e| e["type"] == "answer").collect();
        assert_eq!(answers.len(), 1);
        assert_eq!((&answers[0]["operation"], &answers[0]["by"]), (&json!("c"), &json!("driver")));
    }

    #[test]
    fn a_cancel_that_crashes_is_finished_by_the_same_command() {
        for ends in [["Blocked", "Planned", "Planned"], ["Running", "Running", "Blocked"]] {
            crash_everywhere(ends, |r| cancel(r, &names()), |s| s == "Cancelled");
        }
    }
}
