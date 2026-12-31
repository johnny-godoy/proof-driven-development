//! The units of a run: each one has one step at a time, which is an operation like any other (proposal 0014, sections 1
//! and 2).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). The core says which work comes next (`next_work`) and what an
//! outcome changes (`after`, PROVEN ON CODE). This module gives it the true outcomes. The duties T1 to T10 are in the spec
//! of the unit `unit_loop`.
//!
//! The owner decides about a whole unit with `pdd decide` (`unit_decision.rs`). An approval counts when the owner merged the
//! statements too. Then the driver joins the base branch and the unit, marks the statements `frozen`, and runs the gates of
//! every step on the result.

use super::{Doing, Only, Run};
use crate::config::{Operation, Unit};
use crate::operation::{begin_session, now, OpRecord, RunEnd, NO_FACTS};
use crate::start::KindPlan;
use crate::unit_branch::{
    bring_statements_branch, bring_unit_branch, mark_statements, merge_base_into, same_text, statements_branch,
    take_code_out, unit_branch, Mark, Position,
};
use crate::unit_decision::{does_not_count, left_decision, remove_decision, TakenDecision, UnitDecision, Wish};
use crate::unit_state::{
    file_text, operation_of, parse_unit, unit_ids, unit_states, unit_text, LoopState, UnitState, UnitStep, CHECK, KINDS,
};
use crate::waits::{is_in, waits_for, Plan, Wait};
use pdd_core::machine::spec::{Event, Facts};
use pdd_core::unit_loop::decide::{after, new_unit, next_work};
use pdd_core::unit_loop::spec::{AgentMay, Outcome, Sender, Work};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

/// How the work on one unit ended in this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitEnd {
    /// The statements wait for the owner, and every step before the last check is done. `PlanEnd::approvals` has more.
    WaitForApproval { not_reviewed: Vec<String> },
    /// The allowed attack rounds are used, and this is what the statements still do not kill.
    AskAfterLastRound { text: u64, survivors: String },
    /// This step is Blocked and waits for an answer.
    Blocked { step: String, phase: u32 },
    /// It cannot start yet.
    Waiting(Vec<Wait>),
    /// It is finished, and `merged` says whether its last commit is in the base branch.
    Finished { branch: String, merged: bool, not_reviewed: Vec<String> },
    /// The driver could not go on, for this reason.
    Stopped(String),
}

/// Statements that the owner can approve now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenApproval {
    /// The number of the text, for `pdd decide`.
    pub text: u64,
    /// The branch to read and to merge.
    pub branch: String,
    /// The owner said yes, and only the merge is missing.
    pub said_yes: bool,
    pub merged: bool,
}

pub(super) struct UnitRun {
    unit: Unit,
    /// `None` until its first step.
    state: Option<UnitState>,
    /// The operation of the live step.
    step: Option<String>,
    pub(super) end: Option<UnitEnd>,
    /// The retry budget of each kind.
    retries: BTreeMap<String, u8>,
}

/// Read the units of the commit of the plan, and say which ones cannot run.
pub(super) fn read_units(
    repo: &Path,
    plan: &Plan,
    only: Only,
    kinds: &[KindPlan],
) -> Result<BTreeMap<String, UnitRun>, String> {
    let head = plan.commit.as_str();
    let states = unit_states(repo)?;
    let ids = unit_ids(repo, head)?;
    let is_finished =
        |id: &String| states.get(id).is_some_and(|s| s.at.stage == "Done" && is_in(repo, &s.commit, head));
    let mut units = BTreeMap::new();
    let chosen = |id: &&String| match only {
        Only::Everything => true,
        Only::Unit(name) => name == *id,
        Only::Operation(_) => false,
    };
    if let Only::Unit(name) = only {
        if !ids.iter().any(|id| id == name) {
            return Err(format!("plan/units/{name}.toml is not in the commit HEAD: write the unit file and commit it"));
        }
    }
    if let Some(both) = ids.iter().find(|id| plan.get(id).is_some()) {
        return Err(format!("'{both}' is the name of an operation and of a unit: change one of them"));
    }
    for id in ids.iter().filter(chosen) {
        let text = unit_text(repo, head, id)?.ok_or_else(|| format!("plan/units/{id}.toml is not a file"))?;
        let unit = parse_unit(id, &text)?;
        let state = states.get(id).cloned();
        let mut end = None;
        if let Some(old) = &state {
            // The gates read the unit file of the unit branch, so another text would not count.
            if unit_text(repo, &old.start, id)?.as_deref() != Some(text.as_str()) {
                let why = format!(
                    "plan/units/{id}.toml changed after the unit started from {}: put the old text back",
                    old.start
                );
                end = Some(UnitEnd::Stopped(why));
            }
        } else {
            let wrong = crate::interview::problems_of(&unit, |path| file_text(repo, head, path));
            if !wrong.is_empty() {
                return Err(wrong.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; "));
            }
            let mut waits = Vec::new();
            for other in unit.after.iter().filter(|other| !is_finished(other)) {
                if !ids.contains(other) {
                    return Err(format!("the unit '{id}' waits for '{other}', which is not in plan/units"));
                }
                waits.push(Wait { operation: other.clone(), why: "the unit is not finished and merged".into() });
            }
            end = (!waits.is_empty()).then_some(UnitEnd::Waiting(waits));
        }
        units.insert(id.clone(), UnitRun { unit, state, step: None, end, retries: retries(id, kinds)? });
    }
    Ok(units)
}

/// The retry budget of each kind of step. A step with no gate would pass without a check, so that is an error.
fn retries(id: &str, kinds: &[KindPlan]) -> Result<BTreeMap<String, u8>, String> {
    let one = |kind: &str| {
        let plan = kinds.iter().find(|k| k.kind == kind && !k.gates.is_empty());
        let plan = plan.ok_or_else(|| format!("the unit '{id}' needs a gate of the kind '{kind}' in .pdd/gates/"))?;
        let retries =
            u8::try_from(plan.retries).map_err(|_| format!("the retry budget of '{kind}' is more than 255"))?;
        Ok((kind.to_string(), retries))
    };
    KINDS.into_iter().map(one).collect()
}

/// The part of the unit that a finding wants changed, from the word that it starts with. The order is the order of the
/// loop, so the smallest one is the furthest back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Spec,
    Statements,
    Code,
}

fn part_of(finding: &str) -> Option<Part> {
    let (word, _) = finding.split_once(':')?;
    match word.trim() {
        "spec" => Some(Part::Spec),
        "statements" => Some(Part::Statements),
        "code" => Some(Part::Code),
        _ => None,
    }
}

/// How far back these findings send the unit, or `None` when one of them does not say it.
fn furthest_back<'a>(findings: impl Iterator<Item = &'a String>) -> Option<Part> {
    findings.map(|f| part_of(f)).collect::<Option<Vec<Part>>>()?.into_iter().min()
}

/// How many sessions a unit still needs before it waits for an approval or a merge, when each step passes. While the code is
/// written the statements wait for the owner already, so this counts to the end of the code.
pub(super) fn sessions_before_the_owner(stage: &str) -> u32 {
    match stage {
        // The spec, the statements, the attack and the review.
        "Spec" => 4,
        // A kill needs a new attack round after it.
        "Statements" | "Kill" => 3,
        "Attack" | "Code" => 2,
        "StatementReview" | "CodeReview" => 1,
        // The last check has gates and no session.
        _ => 0,
    }
}

impl Run<'_> {
    /// The stage of a unit that started.
    pub(super) fn stage_of(&self, id: &str) -> Option<&str> {
        self.units.get(id)?.state.as_ref().map(|s| s.at.stage.as_str())
    }

    /// Take one step with a unit that no session or gate run has to end for. Returns whether there was one.
    pub(super) fn advance_units(&mut self) -> bool {
        let ids: Vec<String> = self.units.iter().filter(|(_, u)| u.end.is_none()).map(|(id, _)| id.clone()).collect();
        for id in ids {
            match self.advance_unit(&id) {
                Ok(false) => {}
                Ok(true) => return true,
                Err(why) => {
                    self.end_unit(&id, UnitEnd::Stopped(why));
                    return true;
                }
            }
        }
        false
    }

    fn end_unit(&mut self, id: &str, end: UnitEnd) {
        if let Some(u) = self.units.get_mut(id) {
            u.end = Some(end);
        }
    }

    fn advance_unit(&mut self, id: &str) -> Result<bool, String> {
        if self.approved(id)? {
            return Ok(true);
        }
        let Some(step) = self.units[id].step.clone() else { return self.start_step(id) };
        if let Doing::Ended(RunEnd::Failed(why) | RunEnd::Stopped(why)) = &self.doing[&step] {
            return Err(format!("{step}: {why}"));
        }
        let record = self.records[&step].clone();
        let is_review = self.plan.get(&step).is_some_and(Operation::is_unit_review);
        if record.kind == CHECK && record.state != "Done" {
            return self.advance_check(id, &step, &record);
        }
        match record.state.as_str() {
            "Done" => self.passed(id, &record).map(|()| true),
            // The owner accepted a finding, so the review ends and the unit goes back.
            "Ready" if is_review && !record.accepted.is_empty() => {
                self.step(&step, record.phase, Event::RepairRemovesNode, NO_FACTS)?;
                Ok(true)
            }
            "Cancelled" if is_review && !record.accepted.is_empty() => {
                self.send_back(id, &record.accepted, Sender::Owner).map(|()| true)
            }
            "Cancelled" if is_review && !record.findings.is_empty() => {
                let findings: Vec<String> = record.findings.iter().map(|f| f.text.clone()).collect();
                self.send_back(id, &findings, Sender::Agent).map(|()| true)
            }
            "Cancelled" => Err(format!("{step} was cancelled")),
            _ => Ok(false),
        }
    }

    /// Ask the core for the next work, and add its operation, or end the unit when the owner is next.
    fn start_step(&mut self, id: &str) -> Result<bool, String> {
        let repo = self.writes.repo().to_path_buf();
        let Some(state) = self.units[id].state.clone() else {
            if self.closed.is_some() {
                return Ok(false);
            }
            // The unit starts here. The log names the commit, so a later merge does not move the ground under the unit.
            let at = LoopState::of(&new_unit(self.config.project.unit_loop.attack_rounds));
            let first = UnitState::new(at, &self.plan.commit);
            return self.keep_unit(id, first).map(|()| true);
        };
        let u = &self.units[id];
        let unit = u.unit.clone();
        self.bring_branches(id, &state)?;
        let work = next_work(&state.at.core()?).work;
        let end = match work {
            Work::AskAfterLastRound => {
                let survivors = state.survivors.clone().unwrap_or_default();
                UnitEnd::AskAfterLastRound { text: state.at.text, survivors }
            }
            Work::WaitForApproval => UnitEnd::WaitForApproval { not_reviewed: state.not_reviewed.clone() },
            Work::CheckBranch if state.base.as_ref() != Some(&self.plan.commit) => {
                return self.prepare_check(id, state).map(|()| true);
            }
            Work::Finished => {
                let merged = is_in(&repo, &state.commit, &self.plan.commit);
                UnitEnd::Finished { branch: unit_branch(&unit), merged, not_reviewed: state.not_reviewed.clone() }
            }
            _ => {
                let op = operation_of(&repo, &unit, &state, &work)?.ok_or("no step does this work")?;
                let name = op.id.clone();
                let retries = u.retries.get(&op.kind).copied().unwrap_or(0);
                self.records.entry(name.clone()).or_insert_with(|| OpRecord::new(&op, retries));
                self.plan.operations.retain(|o| o.id != name);
                self.plan.operations.push(op);
                self.doing.insert(name.clone(), Doing::Nothing);
                let u = self.units.get_mut(id).ok_or("no such unit")?;
                u.step = Some(name);
                return Ok(true);
            }
        };
        self.end_unit(id, end);
        Ok(true)
    }

    /// The step passed: give the core its outcome.
    fn passed(&mut self, id: &str, record: &OpRecord) -> Result<(), String> {
        let state = self.state_of_unit(id)?;
        let text = state.at.text;
        let mut next = state.clone();
        next.commit = record.last_commit.clone().ok_or("a step that passed has no commit")?;
        next.reasons = std::mem::take(&mut next.for_the_statements);
        let outcome = match next_work(&state.at.core()?).work {
            Work::WriteSpec => Outcome::SpecDone,
            // T1: each hand-in gets the next number, also one with the same words.
            Work::WriteStatements | Work::KillSurvivors => {
                next.survivors = None;
                next.rejected.clear();
                Outcome::NewText { text: text.checked_add(1).ok_or("no text number is left")? }
            }
            Work::AttackStatements => {
                next.survivors = record.survivors.clone();
                next.rejected = record.rejected.clone();
                Outcome::RoundDone { text, survivors: record.survivors.is_some() }
            }
            Work::ReviewStatements => {
                next.commit =
                    mark_statements(self.writes.repo(), &self.units[id].unit, &next.commit, Mark::Provisional)?;
                next.statements = Some(next.commit.clone());
                Outcome::StatementsReviewed { text }
            }
            Work::WriteCode => Outcome::CodeDone { text },
            Work::ReviewCode => Outcome::CodeReviewed { text },
            Work::CheckBranch => Outcome::BranchChecked { text },
            _ => return Err(format!("{} passed, and the core did not ask for it", record.operation)),
        };
        if let Some(why) = &record.no_reviewer {
            next.not_reviewed.push(format!("{}: {why}", record.operation));
        }
        self.move_unit(id, next, outcome)
    }

    /// The state that the live step works on.
    fn state_of_unit(&self, id: &str) -> Result<UnitState, String> {
        self.units.get(id).and_then(|u| u.state.clone()).ok_or_else(|| format!("the unit '{id}' has not started"))
    }

    /// Whether the findings of this review send the unit back without the owner. The core says whether an agent may do that
    /// now (duty T4). A finding that does not say what must change is a question for the owner.
    pub(super) fn goes_back(&self, name: &str) -> Result<bool, String> {
        let record = &self.records[name];
        let Some(id) = &record.unit else { return Ok(false) };
        let at = self.state_of_unit(id)?.at;
        let is_code_review = at.stage == "CodeReview";
        Ok(match (furthest_back(record.findings.iter().map(|f| &f.text)), next_work(&at.core()?).agent_may) {
            (None, _) | (_, AgentMay::AskOnly) => false,
            (Some(Part::Code), _) => is_code_review,
            (Some(_), may) => matches!(may, AgentMay::SendBack),
        })
    }

    /// Send the unit back for these findings.
    fn send_back(&mut self, id: &str, findings: &[String], by: Sender) -> Result<(), String> {
        let state = self.state_of_unit(id)?;
        let text = state.at.text;
        let of_the_code = state.at.stage == "CodeReview";
        // The owner can accept a finding that does not name a part. Then it is about what was reviewed.
        let reviewed = if of_the_code { Part::Code } else { Part::Statements };
        let outcome = match findings.iter().map(|f| part_of(f).unwrap_or(reviewed)).min() {
            Some(Part::Spec) => Outcome::ChangeSpec { text, by },
            Some(Part::Code) if of_the_code => Outcome::RedoCode { text, by },
            _ => Outcome::ChangeStatements { text, by },
        };
        let next = self.before_going_back(id, state, findings, &outcome)?;
        self.move_unit(id, next, outcome)
    }

    /// The branch and the reasons of a unit that goes back. The code step keeps everything (duty T6).
    fn before_going_back(
        &self,
        id: &str,
        mut next: UnitState,
        reasons: &[String],
        outcome: &Outcome,
    ) -> Result<UnitState, String> {
        // Earlier reasons are still there when their session did not end.
        next.reasons.extend(reasons.iter().cloned());
        if !matches!(outcome, Outcome::RedoCode { .. }) {
            let (repo, unit) = (self.writes.repo(), &self.units[id].unit);
            // T6: no writer of the spec or the statements may find code.
            next.commit = take_code_out(repo, unit, &next.commit)?;
            next.commit = mark_statements(repo, unit, &next.commit, Mark::Red)?;
            (next.statements, next.said_yes, next.base) = (None, false, None);
        }
        Ok(next)
    }

    /// T2: an approval counts when the owner said yes and merged the statements of the same text.
    fn approved(&mut self, id: &str) -> Result<bool, String> {
        let Some(state) = self.units[id].state.as_ref().filter(|s| s.said_yes && !s.at.approved) else {
            return Ok(false);
        };
        let is_merged = |c: &String| is_in(self.writes.repo(), c, &self.plan.commit);
        if !state.statements.as_ref().is_some_and(is_merged) {
            return Ok(false);
        }
        let mut next = state.clone();
        let text = next.at.text;
        next.at = LoopState::of(&after(self.limit_of_rounds(), next.at.core()?, Outcome::Approved { text }));
        if !next.at.approved {
            return Err(format!("the core did not take the approval of text {text}: this is an error of the driver"));
        }
        // The live step goes on: its text did not change.
        self.store_unit(id, next, None)?;
        Ok(true)
    }

    fn limit_of_rounds(&self) -> u32 {
        self.config.project.unit_loop.attack_rounds
    }

    /// Before the last check: the base branch in the work of the unit, and the marks of the approval. The approved text must
    /// be the text that the code was proved against (T2), so the merge may not change it.
    fn prepare_check(&mut self, id: &str, mut next: UnitState) -> Result<(), String> {
        let (repo, unit) = (self.writes.repo().to_path_buf(), self.units[id].unit.clone());
        let read = next.statements.clone().ok_or("an approval with no statements")?;
        let joined = merge_base_into(&repo, &unit, &next.commit, &self.plan.commit)?;
        if !same_text(&repo, &unit, &read, &joined)? {
            return Err("the spec or a statement of this unit changed in your branch after you read it: put it back, or send the unit \
                        back with `pdd decide`"
                .into());
        }
        next.commit = mark_statements(&repo, &unit, &joined, Mark::Frozen)?;
        next.base = Some(self.plan.commit.clone());
        // A check of an earlier run was about another base branch.
        let was_live = self.stop_step(id, next.step)?;
        next.step = next.step.checked_add(u32::from(was_live)).ok_or("no step number is left")?;
        self.keep_unit(id, next)
    }

    /// The last check did not pass. A fault in the work goes back to the implementer when the core allows it (duty T4), and else
    /// it is a question for the owner.
    fn advance_check(&mut self, id: &str, step: &str, record: &OpRecord) -> Result<bool, String> {
        let state = self.state_of_unit(id)?;
        let may_go_back =
            record.fault_in_the_work && !matches!(next_work(&state.at.core()?).agent_may, AgentMay::AskOnly);
        if record.state == "Cancelled" {
            if !may_go_back {
                return Err(format!("{step} was cancelled"));
            }
            let why = record.failure_log.clone().unwrap_or_default();
            let why =
                format!("The last check of the whole branch failed. The statements are approved and stay.\n{why}");
            let outcome = Outcome::RedoCode { text: state.at.text, by: Sender::Agent };
            let next = self.before_going_back(id, state, &[why], &outcome)?;
            return self.move_unit(id, next, outcome).map(|()| true);
        }
        if record.state == "Blocked" && may_go_back {
            self.step(step, record.phase, Event::RepairRemovesNode, NO_FACTS)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Take the decision that the owner left for each unit of this run. Returns whether there was one.
    pub(super) fn take_decisions(&mut self) -> bool {
        let mut any = false;
        // A unit that waits for another one, or that the driver stopped, keeps its decision for a later run.
        let can = |u: &UnitRun| !matches!(u.end, Some(UnitEnd::Waiting(_) | UnitEnd::Stopped(_)));
        let ids: Vec<String> = self.units.iter().filter(|(_, u)| can(u)).map(|(id, _)| id.clone()).collect();
        for id in ids {
            if self.closed.is_some() {
                break;
            }
            match self.take_decision(&id) {
                Ok(taken) => any |= taken,
                Err(why) => {
                    self.end_unit(&id, UnitEnd::Stopped(why));
                    any = true;
                }
            }
        }
        any
    }

    fn take_decision(&mut self, id: &str) -> Result<bool, String> {
        let repo = self.writes.repo().to_path_buf();
        let Some(d) = left_decision(&repo, id)? else { return Ok(false) };
        let not_taken = match &self.units[id].state {
            None => Some("the unit did not start yet".to_string()),
            Some(state) => does_not_count(&state.at, &d),
        };
        if let Some(why) = &not_taken {
            self.writes.log(&json!({ "type": "decision-not-taken", "decision": d, "why": why, "time": now() }))?;
        } else {
            self.decided(id, &d)?;
        }
        remove_decision(&repo, id)?;
        self.decisions.push(TakenDecision { decision: d, not_taken });
        Ok(true)
    }

    /// T5: do what the owner decided. The command and `take_decision` checked that it counts.
    fn decided(&mut self, id: &str, d: &UnitDecision) -> Result<(), String> {
        let mut next = self.state_of_unit(id)?;
        let outcome = d.decision.outcome(d.text);
        let at = LoopState::of(&after(self.limit_of_rounds(), next.at.core()?, d.decision.outcome(d.text)));
        match d.decision {
            // The core hears it when the statements are merged (`approved`). The live step goes on.
            Wish::Approve => (next.said_yes, next.yes_at) = (true, Some(self.plan.commit.clone())),
            Wish::MoreRounds => next.at = at,
            Wish::ChangeStatements if next.at.stage == "Spec" => {
                // The spec writer goes on, and the statement writer reads the reason after it.
                next.at = at;
                next.for_the_statements.push(d.why.clone());
            }
            Wish::ChangeStatements | Wish::ChangeSpec | Wish::RedoCode => {
                let was_live = self.stop_step(id, next.step)?;
                if next.at.stage == "Done" && is_in(self.writes.repo(), &next.commit, &self.plan.commit) {
                    // Its work is in the base branch, and other work came on top of it.
                    (next.start, next.commit) = (self.plan.commit.clone(), self.plan.commit.clone());
                }
                next = self.before_going_back(id, next, std::slice::from_ref(&d.why), &outcome)?;
                next.at = at;
                next.step = next.step.checked_add(u32::from(was_live)).ok_or("no step number is left")?;
            }
        }
        if let Some(u) = self.units.get_mut(id) {
            u.end = None;
        }
        self.store_unit(id, next, Some(d))
    }

    /// The owner sent the unit back, so the step with this number must not count any more. It can also be a step of an earlier
    /// run, which this run did not take up yet. Returns whether there was one.
    fn stop_step(&mut self, id: &str, number: u32) -> Result<bool, String> {
        self.units.get_mut(id).ok_or("no such unit")?.step = None;
        let start = format!("{id}.{number}-");
        let is_it = |(name, r): &(&String, &OpRecord)| r.unit.as_deref() == Some(id) && name.starts_with(&start);
        let Some(name) = self.records.iter().find(is_it).map(|(name, _)| name.clone()) else { return Ok(false) };
        self.live.stop_session(&name);
        let record = &self.records[&name];
        if !matches!(record.state.as_str(), "Done" | "Cancelled") {
            self.step(&name, record.phase, Event::RepairRemovesNode, NO_FACTS)?;
        }
        Ok(true)
    }

    /// The statements that the owner can approve now, for each unit.
    pub(super) fn open_approvals(&self) -> BTreeMap<String, OpenApproval> {
        let one = |(id, u): (&String, &UnitRun)| {
            let state = u.state.as_ref()?;
            let statements = state.statements.as_ref().filter(|_| !state.at.approved)?;
            let open = OpenApproval {
                text: state.at.text,
                branch: statements_branch(&u.unit),
                said_yes: state.said_yes,
                merged: is_in(self.writes.repo(), statements, &self.plan.commit),
            };
            Some((id.clone(), open))
        };
        self.units.iter().filter_map(one).collect()
    }

    /// Hand the outcome to the core, and keep what it gives.
    fn move_unit(&mut self, id: &str, mut next: UnitState, outcome: Outcome) -> Result<(), String> {
        let old = next.at.clone();
        next.at = LoopState::of(&after(self.limit_of_rounds(), old.core()?, outcome));
        // T9: each outcome of this module comes from the work that the core asked for, so it must change something.
        if next.at == old {
            return Err(format!("the core ignored the outcome of step {}: this is an error of the driver", next.step));
        }
        next.step = next.step.checked_add(1).ok_or("no step number is left")?;
        self.keep_unit(id, next)
    }

    /// Store the state of a unit whose step ended.
    fn keep_unit(&mut self, id: &str, state: UnitState) -> Result<(), String> {
        self.units.get_mut(id).ok_or("no such unit")?.step = None;
        self.store_unit(id, state, None)
    }

    /// Store the state, and then move the branches. A crash in between leaves them behind, and the next run brings them on.
    /// `by` is the decision of the owner that led to it. One write holds both, so a crash never loses it.
    fn store_unit(&mut self, id: &str, state: UnitState, by: Option<&UnitDecision>) -> Result<(), String> {
        let mut entry = json!({ "type": "unit", "unit": id, "state": state, "time": now() });
        if let Some(d) = by {
            entry["by_the_owner"] = json!(d);
        }
        self.writes.log(&entry)?;
        self.bring_branches(id, &state)?;
        self.units.get_mut(id).ok_or("no such unit")?.state = Some(state);
        Ok(())
    }

    fn bring_branches(&self, id: &str, state: &UnitState) -> Result<(), String> {
        let (repo, unit) = (self.writes.repo(), &self.units[id].unit);
        bring_unit_branch(repo, unit, &state.commit)?;
        state.statements.as_ref().map_or(Ok(()), |commit| bring_statements_branch(repo, unit, commit))
    }

    /// Start the session of a step, when there is room and no other work holds the files of the unit.
    pub(super) fn next_step_session(
        &mut self,
        name: &str,
        op: &Operation,
        step: &UnitStep,
        resumed: bool,
    ) -> Result<Option<Doing>, String> {
        let files = step.files();
        let head = self.plan.commit.clone();
        if !self.has_room(name, &files, &head)? || !self.nothing_changed()? {
            return Ok(None);
        }
        let held_since = self.writes.log_length()?;
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        record.held = Some(files);
        record.held_since.get_or_insert(held_since);
        record.base = Some(step.from.clone());
        if !resumed {
            let next = self.step(
                name,
                self.records[name].phase,
                Event::SlotAssigned,
                Facts { free_capacity: true, ..NO_FACTS },
            )?;
            if !matches!(next, Doing::Nothing) || self.records[name].state != "Running" {
                return Ok(Some(next));
            }
        }
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        if step.position == Position::Reviewer {
            // No session writes in this step. What it hands in is the commit that the steps before it made.
            record.last_commit = Some(step.from.clone());
            self.writes.store(record)?;
            let phase = record.phase;
            return self
                .step(name, phase, Event::ResultFileWritten, Facts { schema_valid: true, ..NO_FACTS })
                .map(Some);
        }
        let agent = self.agents.get(&op.position).ok_or("the run read no agent file for this position")?;
        let start = begin_session(&mut self.writes, op, record, self.s, agent, &self.config.gates, &head)?;
        self.start_session(name, start.clone());
        Ok(Some(Doing::Session(start)))
    }

    /// How each unit ended. One that did not end waits for an answer, for files, or for the next run.
    pub(super) fn unit_ends(&self) -> Result<Vec<(String, UnitEnd)>, String> {
        let mut ends = Vec::new();
        for (id, u) in &self.units {
            let step = u.step.as_ref().and_then(|name| Some((name, self.records.get(name)?)));
            let end = match (&u.end, step) {
                (Some(end), _) => end.clone(),
                (None, Some((name, r))) if r.state == "Blocked" => {
                    UnitEnd::Blocked { step: name.clone(), phase: r.phase }
                }
                (None, Some((name, _))) if self.closed.is_none() => {
                    let mut op = self.plan.get(name).ok_or("the step is not in the plan")?.clone();
                    let files = op.step.as_ref().map(|s| s.files()).unwrap_or_default();
                    (op.inputs, op.outputs) = (files.inputs, files.outputs);
                    UnitEnd::Waiting(waits_for(self.writes.repo(), &self.plan, &self.records, &op)?)
                }
                _ => {
                    let why = self.closed.clone().unwrap_or_else(|| "it did not start".into());
                    UnitEnd::Stopped(format!("this run starts nothing new: {why}"))
                }
            };
            ends.push((id.clone(), end));
        }
        Ok(ends)
    }
}

#[cfg(test)]
mod tests {
    use super::sessions_before_the_owner;
    use crate::unit_state::LoopState;
    use pdd_core::unit_loop::decide::{after, new_unit, next_work};
    use pdd_core::unit_loop::spec::{LoopUnit, Outcome, Work};

    /// The number is right when it is the number of steps with a session that the core asks for up to the review.
    #[test]
    fn the_number_of_sessions_is_what_the_core_asks_for() {
        fn walk(mut u: LoopUnit) {
            let said = sessions_before_the_owner(&LoopState::of(&u).stage);
            let mut count = 0;
            loop {
                let (text, was) = (u.text, next_work(&u).work);
                let outcome = match was {
                    Work::WriteSpec => Outcome::SpecDone,
                    Work::WriteStatements | Work::KillSurvivors => Outcome::NewText { text: text + 1 },
                    Work::AttackStatements => Outcome::RoundDone { text, survivors: false },
                    Work::ReviewStatements => Outcome::StatementsReviewed { text },
                    Work::WriteCode => Outcome::CodeDone { text },
                    Work::ReviewCode => Outcome::CodeReviewed { text },
                    _ => break,
                };
                count += 1;
                u = after(5, u, outcome);
                if matches!(was, Work::ReviewStatements | Work::ReviewCode) {
                    break;
                }
            }
            assert_eq!(said, count, "{}", LoopState::of(&u).stage);
        }
        let spec = || new_unit(5);
        let statements = || after(5, spec(), Outcome::SpecDone);
        let attack = || after(5, statements(), Outcome::NewText { text: 1 });
        let kill = || after(5, attack(), Outcome::RoundDone { text: 1, survivors: true });
        let review = || after(5, attack(), Outcome::RoundDone { text: 1, survivors: false });
        let code = || after(5, review(), Outcome::StatementsReviewed { text: 1 });
        let code_review = || after(5, code(), Outcome::CodeDone { text: 1 });
        let check = || after(5, code_review(), Outcome::CodeReviewed { text: 1 });
        [spec(), statements(), attack(), kill(), review(), code(), code_review(), check()].into_iter().for_each(walk);
    }
}
