//! A repair of the plan: the tasks that a planner adds before a stuck one, and where they run (proposal 0023).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core decides whether a repair counts
//! (`pdd_core::plan_repair::decide::repair_counts`, PROVEN ON CODE), and `spec.rs` there lists what the driver must do for it.
//!
//! The record of the stuck task holds the new tasks, so they count at once and no session can write them. They run one after the
//! other: each one starts from the commit of the one before it, and the stuck task starts from the last one. So the branch of the
//! stuck task has all the work and the new task files, and the owner reads and merges one change.

use crate::changes::entry_parts;
use crate::config::{read_operation, Config, Operation};
use crate::git::{git_bytes, git_line};
use crate::operation::{load_record, OpRecord};
use crate::postponed::path_of;
use crate::start::KindPlan;
use crate::unit_state::{file_text, is_unit_merged, parse_unit, unit_ids, unit_text, KINDS};
use crate::waits::{in_order, is_merged, Plan, Records};
use pdd_core::facts::decide::ExecAllowedOutput;
use pdd_core::plan_repair::decide::{repair_counts, ExecTask};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// An accepted repair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repair {
    /// "split", "add-task" or "wait".
    pub repair: String,
    /// The words of the planner.
    pub why: String,
    /// Why the task was stuck.
    pub cause: String,
    /// The commit that the first new task starts from.
    pub base: String,
    /// In the order in which they run.
    pub tasks: Vec<NewTask>,
    /// For a "wait": the tasks and the units of the plan that must be finished and merged first.
    #[serde(default)]
    pub waits: Vec<String>,
    #[serde(default)]
    pub units: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTask {
    pub id: String,
    /// The text of its operation file.
    pub text: String,
}

/// A question of a session that pdd answered with words that the owner wrote before (decision 0015).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answered {
    pub question: String,
    /// The file that has the words, in the commit that the run started from.
    pub file: String,
    pub quote: String,
    /// The words of the planner: why the quote settles the question.
    pub why: String,
}

/// What a planner proposes, `repair.toml` in its folder, after its schema check.
#[derive(Debug, Deserialize)]
pub(crate) struct Proposed {
    pub(crate) repair: String,
    pub(crate) why: String,
    #[serde(default)]
    pub(crate) task: Vec<ProposedTask>,
    #[serde(default)]
    pub(crate) wait_for: Vec<String>,
    pub(crate) file: Option<String>,
    pub(crate) quote: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ProposedTask {
    id: String,
    kind: String,
    task: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    #[serde(default)]
    after: Vec<String>,
}

/// Every task that the repairs of this record added, in the order in which they run.
pub(crate) fn new_tasks(record: &OpRecord) -> impl Iterator<Item = &NewTask> {
    record.repairs.iter().flat_map(|r| &r.tasks)
}

/// The commit that the first task of the open repairs starts from, when they added one.
pub(crate) fn base_of_new_tasks(record: &OpRecord) -> Option<&String> {
    record.repairs.iter().find(|r| !r.tasks.is_empty()).map(|r| &r.base)
}

/// Forget the new tasks. A wait stays, because it is about work of the owner's plan and not about the old work.
pub(crate) fn forget_new_tasks(record: &mut OpRecord) {
    record.repairs.retain(|r| r.tasks.is_empty());
}

/// The stuck task that this one was added for.
///
/// A merge brings the new tasks and the stuck one together. So ask only about a task that is not merged.
pub(crate) fn parent_of<'a>(records: &'a Records, name: &str) -> Option<&'a OpRecord> {
    records.values().find(|r| r.state != "Cancelled" && new_tasks(r).any(|t| t.id == name))
}

/// Whether `name` was added for `above`, directly or through others.
pub(crate) fn is_above(records: &Records, above: &str, name: &str) -> bool {
    let mut at = name.to_string();
    // A repair adds only new names, so no way goes round.
    while let Some(parent) = parent_of(records, &at) {
        if parent.operation == above {
            return true;
        }
        at = parent.operation.clone();
    }
    false
}

/// Every task that was added for `name`, directly or through others, and that is not Cancelled. The last one comes first.
pub(crate) fn all_new_below(records: &Records, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    for t in records.get(name).into_iter().flat_map(new_tasks) {
        found.push(t.id.clone());
        found.extend(all_new_below(records, &t.id).into_iter().rev());
    }
    found.retain(|id| records.get(id).is_some_and(|r| r.state != "Cancelled"));
    found.reverse();
    found
}

/// The commit that `name` starts from, when a repair decides it: `Some(None)` while the task before it is not finished, and `None`
/// when no repair is about it.
pub(crate) fn start_of(repo: &Path, records: &Records, name: &str, head: &str) -> Option<Option<String>> {
    let open = |r: &&OpRecord| base_of_new_tasks(r).is_some() && !is_merged(repo, r, head);
    let own = records.get(name).filter(open);
    let stuck = own.or_else(|| parent_of(records, name).filter(open))?;
    let first = base_of_new_tasks(stuck)?.clone();
    let before = new_tasks(stuck).take_while(|t| own.is_some() || t.id != name).last();
    Some(match before {
        None => Some(first),
        Some(t) => records.get(&t.id).filter(|r| r.state == "Done").and_then(|r| r.last_commit.clone()),
    })
}

/// Add the tasks of each accepted repair that `commit` does not have yet, and let the stuck task wait for them. Then add the waits
/// for other work of the plan.
pub(crate) fn add_repairs(repo: &Path, commit: &str, operations: &mut Vec<Operation>) -> Result<(), String> {
    let mut repaired = Vec::new();
    for path in fs::read_dir(repo.join("plan/ops")).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")) else {
            continue;
        };
        if let Some(record) = load_record(repo, name)?.filter(|r| !r.repairs.is_empty() && r.state != "Cancelled") {
            repaired.push(record);
        }
    }
    repaired.retain(|r| !is_merged(repo, r, commit));
    repaired.sort_by(|a, b| a.operation.cmp(&b.operation));
    let waits: Vec<(String, Vec<Repair>)> = repaired.iter().map(|r| (r.operation.clone(), r.repairs.clone())).collect();
    // A new task can be a stuck one too, and it is in the list only after the repair that added it.
    while let Some(i) = repaired.iter().position(|r| operations.iter().any(|o| o.id == r.operation)) {
        let record = repaired.remove(i);
        add_one(operations, &record.operation, new_tasks(&record))?;
    }
    for (stuck, repair) in waits.iter().flat_map(|(name, repairs)| repairs.iter().map(move |r| (name, r))) {
        // What the owner did to the plan since then counts more. A wait that has no end any more, because the other work left the
        // plan, is Cancelled or waits for this task now, is over.
        let mut tasks = Vec::new();
        for t in &repair.waits {
            let is_cancelled = load_record(repo, t)?.is_some_and(|r| r.state == "Cancelled");
            if operations.iter().any(|o| o.id == *t) && !is_cancelled && !reaches(operations, t, stuck) {
                tasks.push(t.clone());
            }
        }
        let mut units = Vec::new();
        for u in &repair.units {
            if unit_text(repo, commit, u)?.is_some() {
                units.push(u.clone());
            }
        }
        add_waits(operations, stuck, &tasks, &units);
    }
    Ok(())
}

/// Whether `from` is `to`, or waits for it, directly or through others.
fn reaches(operations: &[Operation], from: &str, to: &str) -> bool {
    let mut seen = BTreeSet::new();
    let mut next = vec![from];
    while let Some(at) = next.pop() {
        if at == to {
            return true;
        }
        if seen.insert(at) {
            next.extend(operations.iter().filter(|o| o.id == at).flat_map(|o| &o.after).map(String::as_str));
        }
    }
    false
}

/// Let `stuck` wait for these tasks and units. New waits go at the end (duty G4).
fn add_waits(operations: &mut [Operation], stuck: &str, tasks: &[String], units: &[String]) {
    let Some(op) = operations.iter_mut().find(|o| o.id == stuck) else { return };
    for t in tasks.iter().filter(|t| !op.after.contains(t)).cloned().collect::<Vec<_>>() {
        op.after.push(t.clone());
        op.added_waits.push(t);
    }
    for u in units.iter().filter(|u| !op.after_units.contains(u)).cloned().collect::<Vec<_>>() {
        op.after_units.push(u);
    }
}

/// Add these tasks, and let `stuck` wait for them. New waits go at the end (duty G4).
fn add_one<'a>(
    operations: &mut Vec<Operation>,
    stuck: &str,
    tasks: impl Iterator<Item = &'a NewTask>,
) -> Result<(), String> {
    for new in tasks {
        if !operations.iter().any(|o| o.id == new.id) {
            operations.push(read_new(new)?);
        }
        let stuck = operations.iter_mut().find(|o| o.id == stuck).ok_or("the stuck task is not in the plan")?;
        if !stuck.after.contains(&new.id) {
            stuck.after.push(new.id.clone());
        }
    }
    Ok(())
}

fn read_new(new: &NewTask) -> Result<Operation, String> {
    let path = path_of(&new.id);
    read_operation(Path::new(&path), &new.text).map_err(|ps| format!("{path}: {}", ps[0].reason))
}

/// The plan after a repair, and the repair for the record of the stuck task.
pub(crate) struct Checked {
    pub(crate) plan: Plan,
    pub(crate) repair: Repair,
}

/// What the core needs to check a repair, beside the two plans.
struct Question {
    units: Vec<(String, Vec<String>)>,
    kinds: Vec<String>,
    protected: Vec<String>,
    most: u64,
}

impl Question {
    fn new(repo: &Path, config: &Config, kinds: &[KindPlan], plan: &Plan) -> Result<Question, String> {
        Ok(Question {
            units: units_as_tasks(repo, &plan.commit)?,
            kinds: kinds
                .iter()
                .filter(|k| !k.gates.is_empty() && !is_of_a_unit(&k.kind))
                .map(|k| k.kind.clone())
                .collect(),
            protected: protected_paths(repo, config, &plan.commit)?,
            most: config.project.plan.most_new_tasks(),
        })
    }

    fn exec(&self, plan: &Plan) -> Result<Vec<ExecTask>, String> {
        let units = self.units.iter().map(|(name, waits)| Ok(unit_task(name, waits)));
        units.chain(plan.operations.iter().map(exec_task)).collect()
    }

    /// Ask the core.
    fn counts(&self, before: &Plan, after: &Plan, stuck: &str, repaired: u32) -> Result<bool, String> {
        let list = self
            .protected
            .iter()
            .map(|p| entry_parts(p).map(ExecAllowedOutput::Directory))
            .collect::<Result<Vec<_>, _>>()?;
        let kinds = self.kinds.iter().map(|k| bytes(k)).collect();
        let (before, mut after) = (self.exec(before)?, self.exec(after)?);
        // The driver keeps tasks and units in two lists, so a new wait for a task can stand before an old one for a unit. The order says
        // nothing, and the core wants the new ones at the end (duty G4).
        let old = |t: &ExecTask| before.iter().find(|b| b.name == t.name).map(|b| b.waits.clone()).unwrap_or_default();
        for task in after.iter_mut().filter(|t| t.name == bytes(stuck)) {
            let old = old(task);
            task.waits.sort_by_key(|w| old.iter().position(|o| o == w).unwrap_or(old.len()));
        }
        Ok(repair_counts(&before, &after, &bytes(stuck), &kinds, &list, self.most, repaired))
    }
}

/// The words of a text without its line breaks and other space, so a quote may be broken into lines in another way.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether a decision says in its header that it counts no more, or not yet. A file without such a header counts.
fn is_out_of_force(text: &str) -> bool {
    let status = text.lines().find_map(|l| l.trim().strip_prefix("| Status |"));
    status.is_some_and(|s| !s.trim().trim_end_matches('|').trim().eq_ignore_ascii_case("accepted"))
}

/// Check an answer from a decision. The core gets the same plan twice, because the answer changes no plan, and it says whether a
/// repair may still happen (duties G9 and G11).
pub(crate) fn check_answer(
    repo: &Path,
    config: &Config,
    kinds: &[KindPlan],
    plan: &Plan,
    record: &OpRecord,
    proposed: &Proposed,
) -> Result<Answered, String> {
    let (Some(file), Some(quote)) = (&proposed.file, &proposed.quote) else {
        return Err("the answer names no file or no words".into());
    };
    if record.pending.as_ref().is_none_or(|p| p.event != "NeedInfo") {
        return Err("the task asked no question, so no decision can answer it".into());
    }
    let is_there = file_names(repo, &plan.commit)?.lines().any(|f| f == file);
    // The schema has the same rule. A planner must not take the words of a task or of the code for yours.
    let is_of_the_owner = ["decisions/", "requirements/"].iter().any(|d| file.starts_with(d));
    let text = if is_there && is_of_the_owner { file_text(repo, &plan.commit, file)? } else { None };
    let text = text.ok_or_else(|| format!("the answer quotes {file}, which is no file with decisions of yours"))?;
    if is_out_of_force(&text) {
        return Err(format!("the answer quotes {file}, and its status is not Accepted"));
    }
    let quote = words(quote);
    if quote.split(' ').count() < 3 {
        return Err(format!("the quote \"{quote}\" is too short to show what you decided"));
    }
    if !words(&text).contains(&quote) {
        return Err(format!("the quote is not in {file}: \"{quote}\""));
    }
    if !Question::new(repo, config, kinds, plan)?.counts(plan, plan, &record.operation, record.repaired)? {
        return Err(why_refused(&[], &[], &[], 0, record.repaired));
    }
    let question = record.failure_log.clone().unwrap_or_default();
    Ok(Answered { question, file: file.clone(), quote, why: proposed.why.trim().into() })
}

/// Build the plan after this repair, and ask the core whether it counts. An error says why not, in plain words.
pub(crate) fn check(
    repo: &Path,
    config: &Config,
    kinds: &[KindPlan],
    plan: &Plan,
    records: &Records,
    stuck: &str,
    proposed: &Proposed,
) -> Result<Checked, String> {
    if proposed.repair == "wait" {
        return check_wait(repo, config, kinds, plan, records, stuck, proposed);
    }
    let (op, record) = (plan.get(stuck).ok_or("the stuck task is not in the plan")?, &records[stuck]);
    if proposed.repair == "add-task" && proposed.task.len() != 1 {
        return Err("'add-task' adds one task, and this repair has more".into());
    }
    let mut tasks = Vec::new();
    for t in &proposed.task {
        let used =
            plan.get(&t.id).is_some() || records.contains_key(&t.id) || unit_text(repo, &plan.commit, &t.id)?.is_some();
        // A name that left the plan could still be in a log, a branch or a commit (duty G10).
        if used || !git_line(repo, &["rev-list", "-1", &plan.commit, "--", &path_of(&t.id)])?.is_empty() {
            return Err(format!("the name '{}' is taken, or a task had it before", t.id));
        }
        if let Some(other) = t.after.iter().find(|a| !proposed.task.iter().any(|t| t.id == **a)) {
            return Err(format!("the new task '{}' waits for '{other}', which is no new task", t.id));
        }
        tasks.push(NewTask { id: t.id.clone(), text: file_of(op, t)? });
    }
    // They run in the order in which each one comes after what it waits for.
    let order = in_order(tasks.iter().map(read_new).collect::<Result<_, _>>()?)?;
    let place = |t: &NewTask| order.iter().position(|o| o.id == t.id);
    tasks.sort_by_key(place);
    let mut operations = plan.operations.clone();
    add_one(&mut operations, stuck, tasks.iter())?;
    let after = Plan { commit: plan.commit.clone(), operations: in_order(operations)? };

    let new: Vec<&Operation> = after.operations.iter().filter(|o| plan.get(&o.id).is_none()).collect();
    let question = Question::new(repo, config, kinds, plan)?;
    if !question.counts(plan, &after, stuck, record.repaired)? {
        return Err(why_refused(&new, &question.kinds, &question.protected, question.most, record.repaired));
    }
    let base = record.base.clone().ok_or("the stuck task has no commit that it started from")?;
    let cause = record.pending.as_ref().map(|p| p.why.clone()).unwrap_or_default();
    Ok(Checked {
        plan: after,
        repair: Repair {
            repair: proposed.repair.clone(),
            why: proposed.why.trim().into(),
            cause,
            base,
            tasks,
            waits: vec![],
            units: vec![],
        },
    })
}

/// Check a wait for other work of the plan.
fn check_wait(
    repo: &Path,
    config: &Config,
    kinds: &[KindPlan],
    plan: &Plan,
    records: &Records,
    stuck: &str,
    proposed: &Proposed,
) -> Result<Checked, String> {
    let record = &records[stuck];
    if parent_of(records, stuck).is_some_and(|p| !is_merged(repo, p, &plan.commit))
        || base_of_new_tasks(record).is_some()
    {
        return Err("a wait needs a new start from your main branch, and this task stands on work that pdd added and you did not merge yet".into());
    }
    let (mut tasks, mut units) = (Vec::new(), Vec::new());
    for name in &proposed.wait_for {
        if name == stuck {
            return Err("the task cannot wait for itself".into());
        }
        let is_finished = if let Some(op) = plan.get(name) {
            if records.get(name).is_some_and(|r| r.state == "Cancelled") {
                return Err(format!("'{name}' is Cancelled, so the task would wait for ever"));
            }
            if reaches(&plan.operations, name, stuck) {
                return Err(format!("'{name}' waits for this task, so both would wait for ever"));
            }
            if reaches(&plan.operations, stuck, name) {
                return Err(format!("the task waits for '{name}' already"));
            }
            tasks.push(name.clone());
            records.get(&op.id).is_some_and(|r| is_merged(repo, r, &plan.commit))
        } else if unit_text(repo, &plan.commit, name)?.is_some() {
            units.push(name.clone());
            is_unit_merged(repo, name, &plan.commit)?
        } else {
            return Err(format!("the plan has no task or unit '{name}'"));
        };
        // The stuck task can have started before that merge. Then a new start could help, but a person should look.
        if is_finished {
            return Err(format!("'{name}' is finished and merged already, so there is nothing to wait for"));
        }
    }
    let mut operations = plan.operations.clone();
    add_waits(&mut operations, stuck, &tasks, &units);
    let after = Plan { commit: plan.commit.clone(), operations: in_order(operations)? };
    if !Question::new(repo, config, kinds, plan)?.counts(plan, &after, stuck, record.repaired)? {
        return Err(why_refused(&[], &[], &[], 0, record.repaired));
    }
    let repair = Repair {
        repair: proposed.repair.clone(),
        why: proposed.why.trim().into(),
        cause: record.pending.as_ref().map(|p| p.why.clone()).unwrap_or_default(),
        base: record.base.clone().unwrap_or_default(),
        tasks: vec![],
        waits: tasks,
        units,
    };
    Ok(Checked { plan: after, repair })
}

/// The words for a repair that the core refused. The core gives only a no, so this looks for the rule.
fn why_refused(new: &[&Operation], kinds: &[String], protected: &[String], most: u64, repaired: u32) -> String {
    if repaired > 0 {
        return "pdd repaired the plan for this task once already, and nobody answered since".into();
    }
    if new.len() as u64 > most {
        return format!("it adds {} tasks, and the limit is {most}", new.len());
    }
    for op in new {
        if !kinds.contains(&op.kind) {
            return format!("the new task '{}' has the kind '{}', which has no gate", op.id, op.kind);
        }
        for out in &op.outputs {
            if let Some(p) =
                protected.iter().find(|p| crate::postponed::share(std::slice::from_ref(out), std::slice::from_ref(p)))
            {
                return format!(
                    "the new task '{}' may change {out}, and {p} is protected: only you can decide that",
                    op.id
                );
            }
        }
    }
    "the check of repairs refuses it".into()
}

/// The operation file of a new task. It gets the position of the stuck one.
fn file_of(stuck: &Operation, t: &ProposedTask) -> Result<String, String> {
    #[derive(Serialize)]
    struct File<'a> {
        id: &'a str,
        kind: &'a str,
        position: &'a str,
        repairs: &'a str,
        task: &'a str,
        inputs: &'a [String],
        outputs: &'a [String],
        after: &'a [String],
    }
    let file = File {
        id: &t.id,
        kind: &t.kind,
        position: &stuck.position,
        repairs: &stuck.id,
        task: &t.task,
        inputs: &t.inputs,
        outputs: &t.outputs,
        after: &t.after,
    };
    let text = toml::to_string_pretty(&file).map_err(|e| e.to_string())?;
    let text = format!("# pdd added this task, because the task {} was stuck. It is done when this file is on your main branch.\n{text}", stuck.id);
    read_new(&NewTask { id: t.id.clone(), text: text.clone() })?;
    Ok(text)
}

fn bytes(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// A kind that only the steps of a unit use.
fn is_of_a_unit(kind: &str) -> bool {
    KINDS.contains(&kind)
}

fn exec_task(op: &Operation) -> Result<ExecTask, String> {
    let list = |entries: &[String]| {
        entries.iter().map(|e| entry_parts(e).map(ExecAllowedOutput::Directory)).collect::<Result<Vec<_>, _>>()
    };
    // Everything of the file that the other fields do not hold (duty G2).
    let rest = (&op.position, &op.task, &op.due, &op.reason, &op.repairs, &op.inputs, &op.outputs);
    Ok(ExecTask {
        name: bytes(&op.id),
        kind: bytes(&op.kind),
        waits: op.after.iter().map(|a| bytes(a)).chain(op.after_units.iter().map(|u| name_of_unit(u))).collect(),
        inputs: list(&op.inputs)?,
        outputs: list(&op.outputs)?,
        text: serde_json::to_vec(&rest).map_err(|e| e.to_string())?,
    })
}

/// Each unit with what it waits for, in an order that the core accepts, under a name that no task can have (duty G3).
fn units_as_tasks(repo: &Path, commit: &str) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut left = Vec::new();
    for id in unit_ids(repo, commit)? {
        if let Some(text) = unit_text(repo, commit, &id)? {
            left.push((id.clone(), parse_unit(&id, &text)?.after));
        }
    }
    let mut placed: Vec<(String, Vec<String>)> = Vec::new();
    while let Some(i) = left.iter().position(|(_, after)| after.iter().all(|a| placed.iter().any(|(p, _)| p == a))) {
        placed.push(left.remove(i));
    }
    // A circle of units stops the run somewhere else. Here the core refuses it.
    placed.extend(left);
    Ok(placed)
}

/// No task can have this name.
fn name_of_unit(name: &str) -> Vec<u8> {
    bytes(&format!("unit {name}"))
}

fn unit_task(name: &str, waits: &[String]) -> ExecTask {
    let waits = waits.iter().map(|w| name_of_unit(w)).collect();
    ExecTask { name: name_of_unit(name), kind: vec![], waits, inputs: vec![], outputs: vec![], text: vec![] }
}

/// Every path that no new task may change (duty G7). It has more than the method asks for: the text of every unit, also of one that is
/// not approved, and what tells a session how to work.
pub(crate) fn protected_paths(repo: &Path, config: &Config, commit: &str) -> Result<Vec<String>, String> {
    const ALWAYS: [&str; 14] = [
        ".pdd/",
        ".github/workflows/",
        ".gitlab/",
        ".gitlab-ci.yml",
        ".claude/",
        "CLAUDE.md",
        "AGENTS.md",
        ".mcp.json",
        "pdd.toml",
        "trusted.toml",
        "plan/",
        "decisions/",
        "statements/",
        "mutants/",
    ];
    let mut all: Vec<String> = ALWAYS.iter().map(|p| p.to_string()).collect();
    all.extend(config.project.protected.paths.iter().cloned());
    all.extend(config.project.plugin.directory.iter().cloned());
    all.extend(crate::protected_files::scripts(&config.gates).into_iter().map(str::to_string));
    for id in unit_ids(repo, commit)? {
        if let Some(text) = unit_text(repo, commit, &id)? {
            all.push(parse_unit(&id, &text)?.directory);
        }
    }
    all.retain(|p| !p.is_empty());
    all.sort();
    all.dedup();
    Ok(all)
}

/// Each output of the new tasks that no task of the owner names (duty G15).
pub(crate) fn files_nobody_named(plan: &Plan, record: &OpRecord) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for new in new_tasks(record) {
        for out in read_new(new)?.outputs {
            let named = plan.operations.iter().filter(|o| o.repairs.is_none() || o.due.is_some());
            let is_named = named.flat_map(|o| &o.outputs).any(|o| {
                let o = o.trim_end_matches('/');
                out.trim_end_matches('/') == o || out.starts_with(&format!("{o}/"))
            });
            if !is_named && !found.contains(&out) {
                found.push(out);
            }
        }
    }
    Ok(found)
}

/// The names of the files of a commit, for the planner.
pub(crate) fn file_names(repo: &Path, commit: &str) -> Result<String, String> {
    let out = git_bytes(repo, &["ls-tree", "-r", "-z", "--name-only", commit])?;
    Ok(String::from_utf8_lossy(&out).replace('\0', "\n"))
}
