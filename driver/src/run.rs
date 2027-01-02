//! Run one operation, or the whole plan with several sessions at once (proposal 0011; decision 0010).
//!
//! This is I/O outside the verified core (SAMPLED ON CODE). One thread takes every step, writes `plan/` and starts
//! everything. The other threads only wait for a session, or run the gates of one commit. The core decides whether an
//! operation may start (`waits.rs`) and what each event does (`deliver`).
//!
//! - At most `[pool] sessions` worker and reviewer sessions run at once. Gates run one at a time, because one build
//!   already uses every processor core.
//! - A waiting reviewer goes first, because its operation holds files until it is merged. Then the driver takes first what
//!   needs the owner soonest: the fewest sessions until something waits for an approval or a merge, when each one passes
//!   (proposal 0014, "Ask early"). A session that asks a question comes sooner, and nobody can know that before. Operations
//!   with the same number go in the order of their names.
//! - The run uses the plan and the base branch as they are in one commit, the `HEAD` of the main checkout at the start. So
//!   a merge counts in the next run. A commit or a pull in the main checkout during the run looks like a change by a
//!   session.
//! - When something outside a session changed, the driver cannot tell who did it. It stops every live session, no result
//!   of a session or a gate that ran at that time counts, and nothing new starts in this run.
//! - `pdd answer` leaves an answer in `plan/answers/` during a run. The run takes it, and the blocked operation goes on.
//! - A task that gets stuck in this run goes to a planner first (proposal 0023). Its new tasks run at once.
//! - The units of `plan/units/` run too: `run/units.rs` adds the next step of each one as an operation.
//! - Sessions outlive a crash of the driver. The next run stops them before it starts anything.

mod units;

use crate::agent_files::{AgentFiles, PLANNER};
use crate::answer::{today, OwnerRules};
use crate::changes::allowed_outputs;
use crate::cloud::{give_up_old_requests, run_in_cloud};
use crate::config::{Config, Operation, Place, Problem};
use crate::git::{entry_type, git, git_line};
use crate::operation::{
    begin_gates, begin_session, check_log, check_record, deliver, event_name, finish_gates, finish_session,
    give_up_reservation, load_record, log_path, now, record_path, reserve, start_again, take_left_answers,
    valid_operation, write_pending, GateJob, GatesRan, Lock, OpRecord, RunEnd, Settings, Start, Stepped, TakenAnswer,
    NO_FACTS,
};
use crate::own_writes::OwnWrites;
use crate::planner::{self, Planning};
use crate::postponed::{turn, Turn};
use crate::repair::{
    self, all_new_below, base_of_new_tasks, forget_new_tasks, is_above, new_tasks, parent_of, start_of, Answered,
    Checked,
};
use crate::review::{begin_review, finish_review, Review};
use crate::start::{check, KindPlan};
use crate::unit_branch::Position;
use crate::unit_decision::TakenDecision;
use crate::waits::{
    all_finished, circles, has_room, how_far_each_is, is_merged, read_plan, waits_for, Files, Plan, Records,
};
use crate::worker::{remove_worktree_directory, run_worker, stop_marked, WorkerEnd, SESSION_FILES};
use pdd_core::events::spec::Refusal;
use pdd_core::facts::decide::{every_finding_disposed, ExecReview};
use pdd_core::machine::spec::{Action, Event, Facts};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use units::UnitRun;
pub use units::{OpenApproval, UnitEnd};

/// How a run of the whole plan ended.
#[derive(Debug)]
pub struct PlanEnd {
    /// Each operation, in the order of the plan.
    pub operations: Vec<(String, RunEnd)>,
    /// Operations that wait for each other. The owner must cancel or edit one of each circle.
    pub circles: Vec<Vec<String>>,
    /// Each answer that the run took. A session could write one too, so the owner must know every text here.
    pub answers: Vec<TakenAnswer>,
    /// Each unit of `plan/units/`, in the order of the names.
    pub units: Vec<(String, UnitEnd)>,
    /// The statements that wait for the owner, also while the code is written.
    pub approvals: BTreeMap<String, OpenApproval>,
    /// Each decision about a unit that the run took. The owner must know every one here too.
    pub decisions: Vec<TakenDecision>,
}

/// How the work of another thread ended.
enum JobEnd {
    Session(WorkerEnd),
    Gates(Result<GatesRan, String>),
    /// The thread panicked. The driver must not wait for it for ever.
    Panicked,
}

struct Job {
    is_session: bool,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// How often a run looks for an answer that `pdd answer` left.
const LOOK_FOR_ANSWERS: Duration = Duration::from_millis(500);

/// The sessions and the gate run that are live, one for each operation at most.
struct Live {
    jobs: BTreeMap<String, Job>,
    ended: Receiver<(String, JobEnd)>,
    tell: Sender<(String, JobEnd)>,
}

impl Live {
    fn new() -> Live {
        let (tell, ended) = channel();
        Live { jobs: BTreeMap::new(), ended, tell }
    }

    fn start(&mut self, name: &str, is_session: bool, work: impl FnOnce(&AtomicBool) -> JobEnd + Send + 'static) {
        let stop = Arc::new(AtomicBool::new(false));
        let (tell, flag, who) = (self.tell.clone(), stop.clone(), name.to_string());
        let thread = std::thread::spawn(move || {
            let end = catch_unwind(AssertUnwindSafe(|| work(&flag))).unwrap_or(JobEnd::Panicked);
            let _ = tell.send((who, end));
        });
        self.jobs.insert(name.into(), Job { is_session, stop, thread });
    }

    /// Wait until one of them ends, but not longer than `LOOK_FOR_ANSWERS`.
    fn next(&mut self) -> Option<(String, JobEnd)> {
        if self.jobs.is_empty() {
            return None;
        }
        let (name, end) = self.ended.recv_timeout(LOOK_FOR_ANSWERS).ok()?;
        if let Some(job) = self.jobs.remove(&name) {
            let _ = job.thread.join();
        }
        Some((name, end))
    }

    fn sessions(&self) -> u32 {
        self.jobs.values().filter(|j| j.is_session).count() as u32
    }

    fn gates_run(&self) -> bool {
        self.jobs.values().any(|j| !j.is_session)
    }

    /// Stop the session of one operation. Its end still comes.
    fn stop_session(&self, name: &str) {
        if let Some(job) = self.jobs.get(name) {
            job.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Stop every session. A gate run goes on to its end.
    fn stop_sessions(&self) {
        self.jobs.values().for_each(|j| j.stop.store(true, Ordering::Relaxed));
    }
}

impl Drop for Live {
    /// No session outlives the driver, also when it stops with an error.
    fn drop(&mut self) {
        self.stop_sessions();
        for (_, job) in std::mem::take(&mut self.jobs) {
            let _ = job.thread.join();
        }
    }
}

/// What the driver does with an operation now.
enum Doing {
    /// Nothing: the next step comes from the state of the record.
    Nothing,
    Session(Start),
    Gates,
    /// The gates passed. The reviewer waits for a place under the limit.
    NeedsReview,
    Review(Review),
    /// It got stuck in this run. A planner looks at it before the owner is asked.
    NeedsPlanner,
    /// The session is in `planning`.
    Planning,
    Ended(RunEnd),
}

struct Run<'a> {
    config: &'a Config,
    s: &'a Settings,
    /// How a session of each position works.
    agents: AgentFiles,
    limit: u32,
    plan: Plan,
    records: Records,
    /// Each operation that this run may work on, in the order of the names.
    doing: BTreeMap<String, Doing>,
    live: Live,
    writes: OwnWrites,
    /// Why this run starts nothing new.
    closed: Option<String>,
    answers: Vec<TakenAnswer>,
    units: BTreeMap<String, UnitRun>,
    decisions: Vec<TakenDecision>,
    kinds: Vec<KindPlan>,
    /// The operations that got stuck in this run, with the block. An older block has a question for the owner already.
    stuck_now: BTreeMap<String, u32>,
    planning: BTreeMap<String, Planning>,
}

/// What the question for the owner says after a planner looked at the block.
pub(crate) const TRIED: &str = "pdd tried to repair the plan by itself first, and this came of it";
/// The job of a planner has another name than the session of its task, because an answer of the owner can start that one first.
const OF_PLANNER: &str = " planner";

impl Run<'_> {
    fn go(&mut self) {
        loop {
            self.take_decisions();
            while self.start_something() {}
            if let Some((name, end)) = self.live.next() {
                if let Some(stuck) = name.strip_suffix(OF_PLANNER) {
                    let done = self.finish_planner(stuck, end);
                    self.keep_planned(stuck, done);
                } else {
                    let done = self.finish(&name, end);
                    self.keep(&name, done);
                }
            } else if !self.take_answers() && !self.take_decisions() && self.live.jobs.is_empty() {
                return;
            }
        }
    }

    /// Take the answers that the owner left during this run. Returns whether there was one. A run that starts nothing new
    /// leaves them for the next run.
    fn take_answers(&mut self) -> bool {
        if self.closed.is_some() {
            return false;
        }
        let owner = || OwnerRules::read(&self.config.project);
        let taken = match take_left_answers(&mut self.writes, &mut self.records, owner) {
            Ok(taken) => taken,
            Err(why) => {
                // Else the loop would try the same file for ever.
                self.closed = Some(format!("an answer could not be taken: {why}"));
                return false;
            }
        };
        for t in taken.iter().filter(|t| t.not_taken.is_none()) {
            if let Some(doing) = self.doing.get_mut(&t.operation) {
                *doing = Doing::Nothing;
            }
            // The answer is there, so nobody needs the repair.
            self.live.stop_session(&format!("{}{OF_PLANNER}", t.operation));
        }
        let any = !taken.is_empty();
        self.answers.extend(taken);
        any
    }

    /// An error in the work for one operation ends that operation, and the others go on.
    fn keep(&mut self, name: &str, done: Result<Doing, String>) {
        self.doing.insert(name.into(), done.unwrap_or_else(|why| Doing::Ended(RunEnd::Failed(why))));
    }

    /// Take one step that no session or gate run has to end for. Returns whether there was one.
    fn start_something(&mut self) -> bool {
        if self.advance_units() {
            return true;
        }
        let names = self.soonest_question_first();
        for name in &names {
            if let Some(done) = self.advance(name).transpose() {
                self.keep(name, done);
                return true;
            }
        }
        if self.closed.is_some() {
            return false;
        }
        for pick in [Self::next_gates, Self::next_review, Self::next_planner, Self::next_session] {
            for name in &names {
                match pick(self, name) {
                    Ok(None) => {}
                    Ok(Some(doing)) => {
                        self.keep(name, Ok(doing));
                        return true;
                    }
                    Err(why) => {
                        self.keep(name, Err(why));
                        return true;
                    }
                }
                if self.closed.is_some() {
                    return false;
                }
            }
        }
        false
    }

    /// The operations of this run, the one first that needs the owner soonest.
    fn soonest_question_first(&self) -> Vec<String> {
        let mut names: Vec<String> = self.doing.keys().cloned().collect();
        // The sort keeps the order of the names where the numbers are the same.
        names.sort_by_key(|name| {
            self.turn_of_postponed(name).unwrap_or_else(|| {
                match self.records[name].unit.as_ref().and_then(|id| self.stage_of(id)) {
                    Some(stage) => units::sessions_before_the_owner(stage),
                    // The session and its review, and then only the review.
                    None if self.records[name].state == "Gating" => 1,
                    None => 2,
                }
            })
        });
        names
    }

    /// The place of a postponed problem that did not start yet (decision 0015). Other new work has numbers between the two.
    fn turn_of_postponed(&self, name: &str) -> Option<u32> {
        let record = &self.records[name];
        let is_new = record.base.is_none() && matches!(record.state.as_str(), "Planned" | "Ready");
        let project = &self.config.project;
        let today = OwnerRules::read(project).today.or_else(|_| today("UTC")).ok()?;
        let op = self.plan.get(name).filter(|_| is_new)?;
        Some(match turn(op, &self.plan.operations, today, project.review.max_open_deferrals_per_area)? {
            Turn::First => 0,
            Turn::Last => u32::MAX,
        })
    }

    fn is_idle_in(&self, name: &str, state: &str) -> bool {
        matches!(self.doing[name], Doing::Nothing) && self.records[name].state == state
    }

    /// The steps that start nothing: Planned to Ready, and the ends.
    fn advance(&mut self, name: &str) -> Result<Option<Doing>, String> {
        if matches!(self.doing[name], Doing::NeedsPlanner) && self.closed.is_some() {
            self.stuck_now.remove(name);
            return Ok(Some(Doing::Nothing));
        }
        if !matches!(self.doing[name], Doing::Nothing) {
            return Ok(None);
        }
        let repo = self.writes.repo().to_path_buf();
        let record = &self.records[name];
        Ok(Some(match record.state.as_str() {
            "Planned" => {
                let op = self.plan.get(name).ok_or("the operation is not in the plan")?;
                let Some(start) = self.start_of(name).filter(|_| self.closed.is_none()) else { return Ok(None) };
                if !all_finished(&repo, &self.plan, &self.records, op, &start) {
                    return Ok(None);
                }
                let facts = Facts { all_predecessors_done: true, ..NO_FACTS };
                self.step(name, record.phase, Event::PredecessorFinished, facts)?
            }
            "Ready" | "Running" | "Gating" => return Ok(None),
            "Blocked" if self.may_plan(name) => Doing::NeedsPlanner,
            "Blocked" => {
                // A crash may have come between the step and the pending entry: write it if it is missing.
                write_pending(&mut self.writes, record)?;
                Doing::Ended(RunEnd::Blocked { phase: record.phase })
            }
            "Done" => {
                let commit = record.last_commit.clone();
                let no_reviewer = record.no_reviewer.clone();
                Doing::Ended(if record.last_commit == record.base {
                    RunEnd::NoChange { no_reviewer }
                } else if is_merged(&repo, record, &self.plan.commit) {
                    RunEnd::Merged { commit }
                } else if let Some(parent) = parent_of(&self.records, name) {
                    RunEnd::Part { of: parent.operation.clone(), commit }
                } else {
                    RunEnd::Done { commit, no_reviewer }
                })
            }
            "Cancelled" => Doing::Ended(RunEnd::Cancelled),
            other => return Err(format!("the record names an unknown state '{other}'")),
        }))
    }

    /// Hand one event to the core and say what comes next.
    fn step(&mut self, name: &str, tag: u32, ev: Event, facts: Facts) -> Result<Doing, String> {
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let event = event_name(&ev);
        Ok(match deliver(&mut self.writes, record, tag, ev, facts)? {
            Stepped::Dropped => Doing::Ended(RunEnd::Stopped(format!("the core dropped '{event}' of phase {tag}"))),
            Stepped::Refused(r) => {
                let why = match r {
                    Refusal::PhaseNeverGiven => "the phase was never given",
                    Refusal::NoNextPhaseNumber => "no next phase number",
                };
                Doing::Ended(RunEnd::Stopped(format!("the core refused '{event}': {why}")))
            }
            Stepped::Moved(Action::Rejected) => {
                Doing::Ended(RunEnd::Stopped(format!("the machine ignored '{event}' in {}", record.state)))
            }
            // The next turn does what the new state asks.
            Stepped::Moved(_) => {
                if record.state == "Blocked" {
                    self.stuck_now.insert(name.into(), record.phase);
                }
                Doing::Nothing
            }
        })
    }

    /// Drop the work of each operation that started and now waits for an operation whose work its base commit does not have,
    /// because the owner changed the plan (decision 0010). It frees its files at once: the other operation may need them.
    fn drop_outdated_work(&mut self) -> Result<(), String> {
        let repo = self.writes.repo().to_path_buf();
        self.drop_outdated_repairs()?;
        for op in self.plan.operations.clone() {
            let record = &self.records[&op.id];
            let Some(base) = record.base.clone().filter(|_| !matches!(record.state.as_str(), "Done" | "Cancelled"))
            else {
                continue;
            };
            if all_finished(&repo, &self.plan, &self.records, &op, &base) {
                continue;
            }
            if record.state == "Gating" {
                let phase = record.phase;
                let record = self.records.get_mut(&op.id).ok_or("the operation has no record")?;
                record.failure_log =
                    Some("the plan changed: this work needs a commit that its base does not have".into());
                self.step(&op.id, phase, Event::GateFails, NO_FACTS)?;
            }
            let record = self.records.get_mut(&op.id).ok_or("the operation has no record")?;
            start_again(&mut self.writes, record)?;
        }
        Ok(())
    }

    /// A reopened operation reserves its files when everything before it is finished, and gives them up when that is no
    /// longer so, for example because the owner changed the plan. First all give up, then the others reserve.
    fn reserve_for_reopened(&mut self) -> Result<(), String> {
        let repo = self.writes.repo().to_path_buf();
        let mut may = Vec::new();
        for op in self.plan.operations.clone() {
            let record = &self.records[&op.id];
            if !record.reopened || record.base.is_some() || record.state == "Cancelled" {
                continue;
            }
            if all_finished(&repo, &self.plan, &self.records, &op, &self.plan.commit) {
                may.push(op);
            } else if record.held.is_some() {
                let record = self.records.get_mut(&op.id).ok_or("the operation has no record")?;
                give_up_reservation(&mut self.writes, record)?;
            }
        }
        for op in may {
            let record = self.records.get_mut(&op.id).ok_or("the operation has no record")?;
            if record.held.is_none() {
                reserve(&mut self.writes, record, &op)?;
            }
        }
        Ok(())
    }

    /// Before something starts: look for a change by others, so that it is not blamed on what starts now. Returns whether
    /// it may start.
    fn nothing_changed(&mut self) -> Result<bool, String> {
        if self.live.jobs.is_empty() {
            self.writes.accept_all()?;
        } else {
            self.look_for_changes()?;
        }
        Ok(self.closed.is_none())
    }

    /// When something outside changed: stop the sessions, and start nothing new. Everything that is live now ends with this
    /// reason. The true records are in memory, so write them again over what may be forged.
    fn look_for_changes(&mut self) -> Result<(), String> {
        if let Some(why) = self.writes.changed_by_others()? {
            self.live.stop_sessions();
            let repo = self.writes.repo().to_path_buf();
            for r in self.records.values().filter(|r| r.phase > 0 || record_path(&repo, &r.operation).exists()) {
                self.writes.store(r)?;
            }
            self.closed.get_or_insert(why);
        }
        Ok(())
    }

    fn next_gates(&mut self, name: &str) -> Result<Option<Doing>, String> {
        if !self.is_idle_in(name, "Gating") || self.live.gates_run() || !self.nothing_changed()? {
            return Ok(None);
        }
        let op = self.plan.get(name).ok_or("the operation is not in the plan")?;
        if op.is_unit_review() {
            // The gates passed in the steps before it.
            return Ok(Some(Doing::NeedsReview));
        }
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let job: GateJob = begin_gates(&mut self.writes, self.config, op, record, self.s)?;
        self.live.start(name, false, move |_| JobEnd::Gates(job.run()));
        Ok(Some(Doing::Gates))
    }

    /// Whether one more session of this operation may start, seen from the commit `base`.
    fn has_room(&self, name: &str, files: &Files, base: &str) -> Result<bool, String> {
        has_room(self.writes.repo(), &self.records, name, files, self.live.sessions(), self.limit, base)
    }

    fn next_review(&mut self, name: &str) -> Result<Option<Doing>, String> {
        if !matches!(self.doing[name], Doing::NeedsReview) {
            return Ok(None);
        }
        let record = &self.records[name];
        let files = record.held.clone().unwrap_or_default();
        let base = record.base.clone().ok_or("a review with no base commit")?;
        if !self.has_room(name, &files, &base)? || !self.nothing_changed()? {
            return Ok(None);
        }
        let op = self.plan.get(name).ok_or("the operation is not in the plan")?;
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let commit = record.last_commit.clone().ok_or("a review with no commit")?;
        match begin_review(&mut self.writes, op, record, &commit, self.s, self.agents.reviewer())? {
            Err(no_reviewer) => self.reviewed(name, &no_reviewer).map(Some),
            Ok(review) => {
                self.start_session(name, review.start());
                Ok(Some(Doing::Review(review)))
            }
        }
    }

    fn next_session(&mut self, name: &str) -> Result<Option<Doing>, String> {
        let resumed = self.is_idle_in(name, "Running");
        if !resumed && !self.is_idle_in(name, "Ready") {
            return Ok(None);
        }
        let op = self.plan.get(name).ok_or("the operation is not in the plan")?.clone();
        if let Some(step) = &op.step {
            return self.next_step_session(name, &op, step, resumed);
        }
        let Some(head) = self.start_of(name) else { return Ok(None) };
        let record = &self.records[name];
        let files = Files::of(&op).and(record.held.as_ref());
        let base = record.base.clone().unwrap_or_else(|| head.clone());
        let repo = self.writes.repo().to_path_buf();
        let may_start = |base: &str| -> Result<bool, String> {
            Ok(all_finished(&repo, &self.plan, &self.records, &op, base) && self.has_room(name, &files, base)?)
        };
        // The base branch can have a commit that the operation's own base has not, after the owner changed the plan.
        let again = !may_start(&base)?;
        if again && (base == head || !may_start(&head)?) {
            return Ok(None);
        }
        if !self.nothing_changed()? {
            return Ok(None);
        }
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        if again {
            // It keeps its age, with which it may take its files now. Else a reservation that waits for it would be older
            // than its new hold, and the two would wait for each other.
            let since = record.held_since;
            start_again(&mut self.writes, record)?;
            record.held_since = since;
        }
        // Also for a session that a crash stopped: the owner may have added files since.
        record.held = Some(files);
        if record.held_since.is_none() {
            record.held_since = Some(self.writes.log_length()?);
        }
        record.reopened = false;
        if !resumed {
            let tag = record.phase;
            let facts = Facts { free_capacity: true, ..NO_FACTS };
            let next = self.step(name, tag, Event::SlotAssigned, facts)?;
            if !matches!(next, Doing::Nothing) || self.records[name].state != "Running" {
                return Ok(Some(next));
            }
        }
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let agent = self.agents.get(&op.position).ok_or("the run read no agent file for this position")?;
        let start = begin_session(&mut self.writes, &op, record, self.s, agent, &self.config.gates, &head)?;
        let copy = start.clone();
        self.start_session(name, copy);
        Ok(Some(Doing::Session(start)))
    }

    /// The commit that a new session of this operation starts from. `None` while a task that must come first is not finished.
    fn start_of(&self, name: &str) -> Option<String> {
        start_of(self.writes.repo(), &self.records, name, &self.plan.commit)
            .unwrap_or_else(|| Some(self.plan.commit.clone()))
    }

    /// Whether a planner may look at the open block. The findings of a reviewer always wait for the owner, and so does each block of a
    /// unit.
    fn may_plan(&self, name: &str) -> bool {
        let record = &self.records[name];
        let is_review = record.pending.as_ref().is_none_or(|p| p.event == "AllGatesPass");
        self.closed.is_none()
            && self.stuck_now.get(name) == Some(&record.phase)
            && self.agents.get(PLANNER).is_some()
            && record.unit.is_none()
            && record.repaired == 0
            && !is_review
    }

    fn next_planner(&mut self, name: &str) -> Result<Option<Doing>, String> {
        // The owner can answer a block while its planner still ends, and then the task can get stuck again.
        let is_busy = self.planning.contains_key(name);
        if !matches!(self.doing[name], Doing::NeedsPlanner)
            || is_busy
            || self.live.sessions() >= self.limit
            || !self.nothing_changed()?
        {
            return Ok(None);
        }
        // Whatever happens now, this block gets no second planner.
        self.stuck_now.remove(name);
        let how_far = how_far_each_is(self.writes.repo(), &self.plan, &self.records, name)?;
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let agent = self.agents.get(PLANNER).ok_or("the run read no agent file for the planner")?;
        match planner::begin(&mut self.writes, self.config, &self.kinds, &self.plan, &how_far, record, self.s, agent) {
            Ok(Some(planning)) => {
                self.start_session(&format!("{name}{OF_PLANNER}"), planning.start());
                self.planning.insert(name.into(), planning);
                Ok(Some(Doing::Planning))
            }
            Ok(None) => Ok(Some(Doing::Nothing)),
            Err(why) => self.not_repaired(name, &why).map(Some),
        }
    }

    /// The end of a planner. `None` when the owner answered the block first.
    fn finish_planner(&mut self, name: &str, end: JobEnd) -> Result<Option<Doing>, String> {
        self.look_for_changes()?;
        let planning = self.planning.remove(name).ok_or("no planner ran for this operation")?;
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        if record.running.as_ref() == Some(&planning.mark) {
            record.running = None;
            self.writes.store(record)?;
        }
        if record.state != "Blocked" || record.phase != planning.phase {
            return Ok(None);
        }
        let end = match (end, &self.closed) {
            (_, Some(why)) => Err(why.clone()),
            (JobEnd::Session(end), None) => planner::proposal(&planning, end),
            _ => Err("the thread of its session failed".into()),
        };
        let repo = self.writes.repo().to_path_buf();
        if let Some(p) = end.as_ref().ok().filter(|p| p.repair == "answer") {
            let checked = repair::check_answer(&repo, self.config, &self.kinds, &self.plan, &self.records[name], p);
            return match checked {
                Ok(answered) => self.apply_answer_from_a_decision(name, answered).map(Some),
                Err(why) => self.not_repaired(name, &why).map(Some),
            };
        }
        let checked = end
            .and_then(|p| repair::check(&repo, self.config, &self.kinds, &self.plan, &self.records, name, &p))
            .and_then(|c| {
                // The check of the start, for the new tasks. It gives them records.
                check_operations(&repo, &c.plan, &self.kinds, &mut self.records).map(|()| c)
            });
        match checked {
            Ok(checked) => self.apply_repair(name, checked).map(Some),
            Err(why) => self.not_repaired(name, &why).map(Some),
        }
    }

    /// Let the task go on with words that the owner wrote before. The log first, as for every repair (duty G9). The work stays, as after
    /// an answer that the owner gives now.
    fn apply_answer_from_a_decision(&mut self, name: &str, answered: Answered) -> Result<Doing, String> {
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let phase = record.phase;
        self.writes.log(&json!({ "type": "answer-from-a-decision", "operation": name, "phase": phase, "answered": answered, "time": now() }))?;
        record.answer = Some(format!(
            "pdd answers your question with words that the owner wrote before, in {}:\n\n\"{}\"\n\nThe owner did not see your question yet. \
             If these words are about another case, do not stretch them: end with need-info again, and say what differs. Then the owner \
             answers.",
            answered.file, answered.quote
        ));
        record.answered.push(answered);
        record.repaired += 1;
        self.step(name, phase, Event::AnswerOrRepairApplied, Facts { repair_valid: true, ..NO_FACTS })
    }

    fn keep_planned(&mut self, name: &str, done: Result<Option<Doing>, String>) {
        match done {
            Ok(None) => {}
            Ok(Some(doing)) => self.keep(name, Ok(doing)),
            Err(why) => self.keep(name, Err(why)),
        }
    }

    /// The block goes to the owner, as the block that it is (duty G12), with what came of the planner.
    fn not_repaired(&mut self, name: &str, why: &str) -> Result<Doing, String> {
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        self.writes.log(
            &json!({ "type": "not-repaired", "operation": name, "phase": record.phase, "why": why, "time": now() }),
        )?;
        if let Some(pending) = &mut record.pending {
            pending.why = format!("{}\n\n{TRIED}: {why}", pending.why.trim_end());
        }
        self.writes.store(record)?;
        Ok(Doing::Nothing)
    }

    /// Use the new plan. The log has the repair before anything uses it (duty G9), and one write of the record has the new tasks, the
    /// count and the new state.
    fn apply_repair(&mut self, name: &str, checked: Checked) -> Result<Doing, String> {
        let Checked { plan, repair } = checked;
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        let phase = record.phase;
        self.writes
            .log(&json!({ "type": "repair", "operation": name, "phase": phase, "repair": repair, "time": now() }))?;
        let ids: Vec<String> = repair.tasks.iter().map(|t| t.id.clone()).collect();
        let kept = (record.held.clone(), record.held_since);
        record.forget_work();
        // A task that waits has no work, so it frees its files: the other one may need them (duty G14).
        let what_now = if ids.is_empty() {
            let waits = [repair.waits.clone(), repair.units.clone()].concat().join(", ");
            format!(
                "so pdd let it wait for other work: {waits}. That work is finished, and it is in your folder. Start your task from the \
                 beginning."
            )
        } else {
            (record.held, record.held_since) = kept;
            format!(
                "so pdd put these tasks before it: {}. They are finished, and their work is in your folder. Do what is left of your task, \
                 and check the whole of it. When nothing is left, change nothing, and say so in your notes.",
                ids.join(", ")
            )
        };
        record.failure_log = Some(format!("This task was stuck, {what_now}\n\nWhy it was stuck:\n{}", repair.cause));
        record.repairs.push(repair);
        record.repaired += 1;
        let done = self.step(name, phase, Event::AnswerOrRepairApplied, Facts { repair_valid: true, ..NO_FACTS })?;
        self.plan = plan;
        for id in ids {
            self.doing.insert(id, Doing::Nothing);
        }
        Ok(done)
    }

    /// The new tasks of a repair stand on the commit where the stuck task started. When the owner put something else before the stuck
    /// task since then, they stand on old work: cancel them, and let the stuck task start again.
    fn drop_outdated_repairs(&mut self) -> Result<(), String> {
        let repo = self.writes.repo().to_path_buf();
        for op in self.plan.operations.clone() {
            let record = &self.records[&op.id];
            let Some(first) =
                base_of_new_tasks(record).filter(|_| !is_merged(&repo, record, &self.plan.commit)).cloned()
            else {
                continue;
            };
            let own: Vec<String> = new_tasks(record).map(|t| t.id.clone()).collect();
            let mut without = op.clone();
            without.after.retain(|a| !own.contains(a));
            if all_finished(&repo, &self.plan, &self.records, &without, &first) {
                continue;
            }
            for id in all_new_below(&self.records, &op.id) {
                let phase = self.records[&id].phase;
                self.step(&id, phase, Event::RepairRemovesNode, NO_FACTS)?;
                self.records.get_mut(&id).ok_or("a new task has no record")?.held = None;
                self.plan.operations.retain(|o| o.id != id);
                self.doing.remove(&id);
            }
            if let Some(o) = self.plan.operations.iter_mut().find(|o| o.id == op.id) {
                o.after = without.after;
            }
            let record = self.records.get_mut(&op.id).ok_or("the operation has no record")?;
            forget_new_tasks(record);
            start_again(&mut self.writes, record)?;
        }
        Ok(())
    }

    fn start_session(&mut self, name: &str, start: Start) {
        let mark = start.mark.clone();
        let (command, timeout, place) = (self.s.worker_command.clone(), self.s.worker_timeout, self.s.place);
        let repo = self.writes.repo().to_path_buf();
        self.live.start(name, true, move |stop| {
            JobEnd::Session(match place {
                Place::Here => run_worker(&command, &start.dir, &start.brief_path, &start.brief, timeout, &mark, stop),
                Place::Cloud => run_in_cloud(&repo, &start.dir, &start.brief, timeout, stop),
            })
        });
    }

    /// Hand in the end of a session or a gate run, tagged with the phase that it started in.
    fn finish(&mut self, name: &str, end: JobEnd) -> Result<Doing, String> {
        let doing = self.doing.insert(name.into(), Doing::Nothing);
        self.look_for_changes()?;
        let changed = self.closed.clone();
        let op = self.plan.get(name).ok_or("the operation is not in the plan")?;
        let record = self.records.get_mut(name).ok_or("the operation has no record")?;
        if record.state == "Cancelled" {
            // The owner sent the unit back while this ran.
            record.running = None;
            self.writes.store(record)?;
            return Ok(Doing::Ended(RunEnd::Cancelled));
        }
        let phase = record.phase;
        match (doing, end) {
            (Some(Doing::Session(start)), JobEnd::Session(end)) => {
                let (ev, schema_valid) = finish_session(&mut self.writes, op, record, &start, end, changed)?;
                self.step(name, start.brief.phase, ev, Facts { schema_valid, ..NO_FACTS })
            }
            (Some(Doing::Gates), JobEnd::Gates(ran)) => {
                let of_a_unit = op.step.is_some();
                if finish_gates(&mut self.writes, self.config, record, self.s, ran?, changed)? {
                    // The reviews of a unit are steps of their own.
                    if of_a_unit {
                        self.reviewed(name, &ExecReview::NoReviewer)
                    } else {
                        Ok(Doing::NeedsReview)
                    }
                } else {
                    self.step(name, phase, Event::GateFails, NO_FACTS)
                }
            }
            (Some(Doing::Review(review)), JobEnd::Session(end)) => {
                let end = finish_review(&mut self.writes, record, review, end, changed)?;
                if self.goes_back(name)? {
                    return self.step(name, phase, Event::RepairRemovesNode, NO_FACTS);
                }
                self.reviewed(name, &end)
            }
            _ => Err("the thread of its session or its gates failed".into()),
        }
    }

    fn reviewed(&mut self, name: &str, review: &ExecReview) -> Result<Doing, String> {
        let record = &self.records[name];
        let (phase, work) = (record.phase, record.last_commit.clone().unwrap_or_default().into_bytes());
        let every_finding_disposed = every_finding_disposed(review, &work);
        self.step(name, phase, Event::AllGatesPass, Facts { every_finding_disposed, ..NO_FACTS })
    }

    /// How each operation ended. One that did not end waits for something, or for the next run.
    ///
    /// For the whole plan, this also names each started operation whose file left the plan and whose work is not merged.
    fn ends(mut self, whole_plan: bool) -> Result<PlanEnd, String> {
        let mut operations = Vec::new();
        let mut waits = BTreeMap::new();
        for op in self.plan.operations.iter().filter(|o| o.step.is_none()) {
            let end = match self.doing.remove(&op.id) {
                None => continue,
                Some(Doing::Ended(end)) => end,
                Some(_) => match &self.closed {
                    Some(why) => RunEnd::Stopped(format!("this run starts nothing new: {why}")),
                    None => {
                        // An operation can always start again from the base branch, so only what that lacks counts.
                        let list = waits_for(self.writes.repo(), &self.plan, &self.records, op)?;
                        waits.insert(op.id.clone(), list.clone());
                        RunEnd::Waiting(list)
                    }
                },
            };
            operations.push((op.id.clone(), end));
        }
        let left = |r: &&OpRecord| {
            let open = r.phase > 0 && r.state != "Cancelled" && !is_merged(self.writes.repo(), r, &self.plan.commit);
            whole_plan && open && r.unit.is_none() && self.plan.get(&r.operation).is_none()
        };
        for r in self.records.values().filter(left) {
            let end = match r.state.as_str() {
                "Blocked" => RunEnd::Blocked { phase: r.phase },
                "Done" => RunEnd::Done { commit: r.last_commit.clone(), no_reviewer: r.no_reviewer.clone() },
                state => RunEnd::Stopped(format!("it is {state}, and its file is no longer in the plan")),
            };
            operations.push((r.operation.clone(), end));
        }
        let units = self.unit_ends()?;
        let approvals = self.open_approvals();
        Ok(PlanEnd {
            operations,
            circles: circles(&waits),
            answers: self.answers,
            units,
            approvals,
            decisions: self.decisions,
        })
    }
}

/// Every stored record. `plan/ops` holds one file for each operation that ran.
pub(crate) fn load_records(repo: &Path) -> Result<Records, String> {
    let mut records = Records::new();
    let Ok(entries) = fs::read_dir(repo.join("plan").join("ops")) else { return Ok(records) };
    for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let name = path.file_stem().and_then(|s| s.to_str()).ok_or("a record has a file name that is not UTF-8")?;
        if let Some(record) = load_record(repo, name)? {
            check_record(repo, &record)?;
            records.insert(name.to_string(), record);
        }
    }
    Ok(records)
}

/// What is wrong with the paths of an operation, or with its kind when it ran before under another one.
fn check_files(repo: &Path, plan: &Plan, stored: Option<&OpRecord>, op: &Operation) -> Result<(), String> {
    // Git does not start with such a path, and that would look like an error of git.
    if let Some(entry) = op.outputs.iter().chain(&op.inputs).find(|p| p.contains('\0')) {
        return Err(format!("the operation '{}': the entry {entry:?} has a NUL byte, and no path can have one", op.id));
    }
    let base = stored.and_then(|r| r.base.as_ref()).unwrap_or(&plan.commit);
    let paths = allowed_outputs(repo, base, &op.outputs).and_then(|_| Files::of(op).exec(&op.id));
    paths.map_err(|e| format!("the operation '{}': {e}", op.id))?;
    if let Some(own) = op.inputs.iter().chain(&op.outputs).find(|p| SESSION_FILES.contains(&p.as_str())) {
        return Err(format!("the operation '{}' names {own}, where the driver puts a file of its own", op.id));
    }
    match stored.filter(|r| r.kind != op.kind) {
        Some(r) => Err(format!("the operation '{}' is of the kind '{}'", op.id, r.kind)),
        None => Ok(()),
    }
}

/// The retry budget of an operation, or why its kind has none. A budget that is too high is a mistake in `pdd.toml`.
fn retries_of(kinds: &[KindPlan], op: &Operation) -> Result<u8, Problem> {
    let kind = kinds.iter().find(|k| k.kind == op.kind).ok_or_else(|| Problem {
        file: file_of(op),
        reason: format!("no gate or budget names the kind '{}'", op.kind),
    })?;
    u8::try_from(kind.retries).map_err(|_| Problem {
        file: "pdd.toml".into(),
        reason: format!("the retry budget of '{}' is {}, more than the machine's 255", op.kind, kind.retries),
    })
}

fn file_of(op: &Operation) -> String {
    format!("plan/operations/{}.toml", op.id)
}

/// Check each operation of the plan before any session starts, and give each one that never ran a new record. The record
/// is stored with its first step.
fn check_operations(repo: &Path, plan: &Plan, kinds: &[KindPlan], records: &mut Records) -> Result<(), String> {
    for op in &plan.operations {
        check_files(repo, plan, records.get(&op.id), op)?;
        let retries = retries_of(kinds, op).map_err(|p| p.reason)?;
        records.entry(op.id.clone()).or_insert_with(|| OpRecord::new(op, retries));
    }
    Ok(())
}

/// The mistakes for which `check_operations` stops a run, for `pdd check`: of each operation the first wrong path, and a kind
/// that no gate or budget names. A kind that changed after the operation ran shows only when its paths are right. This writes
/// nothing. Without `kinds`, because the configuration has a problem of its own, it does not look for a kind that nothing names.
/// A problem that several operations share comes once. When a record or the log cannot be read, that is the only problem. When git
/// cannot read the commit in which it looks for the paths, that is a problem of the repository, and not of the operation file.
pub fn problems_of_operations(repo: &Path, plan: &Plan, kinds: Option<&[KindPlan]>) -> Vec<Problem> {
    let records = match load_records(repo) {
        Ok(records) => records,
        Err(reason) => {
            // An error about a file starts with its path, and `load_records` reads the log too.
            let is_the_log = reason.starts_with(&format!("{}: ", log_path(repo).display()));
            let file = if is_the_log { "plan/events.jsonl" } else { "plan/ops" };
            return vec![Problem { file: file.into(), reason }];
        }
    };
    let mut problems = Vec::new();
    for op in &plan.operations {
        let stored = records.get(&op.id);
        let files = check_files(repo, plan, stored, op).err().map(|reason| {
            if !reason.strip_prefix(&format!("the operation '{}': ", op.id)).is_some_and(is_error_of_git) {
                return Problem { file: file_of(op), reason };
            }
            // `check_files` looks in the commit from which the operation started, when there is one.
            let Some(base) = stored.and_then(|r| r.base.as_ref()).filter(|base| **base != plan.commit) else {
                return last_commit_is_unreadable();
            };
            let why = format!(
                "git cannot read the commit {base}, from which the operation '{}' started, so pdd cannot check its \
                 outputs: 'git fsck' can show what is damaged",
                op.id
            );
            Problem { file: ".".into(), reason: why }
        });
        let kind = kinds.and_then(|k| retries_of(k, op).err());
        for problem in files.into_iter().chain(kind) {
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        }
    }
    problems
}

/// Whether `git_bytes` gave this error. It starts each one in this way.
fn is_error_of_git(reason: &str) -> bool {
    reason.starts_with("git [")
}

fn last_commit_is_unreadable() -> Problem {
    let why = "git cannot read the last commit, so pdd cannot read the plan: 'git fsck' can show what is damaged";
    Problem { file: ".".into(), reason: why.into() }
}

/// The problems behind an error of `read_plan`, for `pdd check`. `read_plan` reads the records in `plan/ops` too, and it stops at
/// the first one that it cannot read. So `reason` is about the operation files only when no record gives it. When it is an error of a
/// git command, git cannot read the last commit, and the error is not about an operation file. Mistakes in those files may not show
/// until git can read the commit, because `read_plan` stops at such an error.
pub fn problems_of_unread_plan(repo: &Path, reason: String) -> Vec<Problem> {
    let mut records = Vec::new();
    for path in fs::read_dir(repo.join("plan/ops")).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")) else {
            continue;
        };
        records.extend(load_record(repo, name).err());
    }
    records.sort();
    let of_operations = (!records.contains(&reason)).then(|| {
        if is_error_of_git(&reason) {
            last_commit_is_unreadable()
        } else {
            Problem { file: "plan/operations".into(), reason }
        }
    });
    let of_records = records.into_iter().map(|reason| Problem { file: "plan/ops".into(), reason });
    of_operations.into_iter().chain(of_records).collect()
}

/// Whether the repository has no commit yet, so that it cannot have an operation. An error when git does not
/// start, or finds no repository.
pub fn has_no_commit_yet(repo: &Path) -> Result<bool, String> {
    // A program does not start in a directory that does not exist either, and then git is not what is missing.
    if let Some(e) = git(repo).arg("--version").output().err().filter(|_| repo.is_dir()) {
        return Err(format!("git did not start, and pdd needs it to read the plan: {e}"));
    }
    git_line(repo, &["rev-parse", "--git-dir"]).map_err(|e| {
        format!("pdd reads the plan from the last commit of a git repository, and git finds none here: {e}")
    })?;
    // HEAD names a branch that does not exist. Every other HEAD that git cannot read is a fault, and `read_plan` reports it.
    let Ok(branch) = git_line(repo, &["symbolic-ref", "--quiet", "HEAD"]) else { return Ok(false) };
    // `output` keeps what git prints about a damaged commit away from the terminal.
    let found = git(repo)
        .args(["show-ref", "--verify", "--quiet", &branch])
        .output()
        .map_err(|e| format!("git show-ref: {e}"))?;
    Ok(found.status.code() == Some(1))
}

/// An operation that waits for a Cancelled one can never start, so the plan has a mistake (decision 0010).
fn refuse_waits_for_cancelled(plan: &Plan, records: &Records) -> Result<(), String> {
    let is = |name: &String, state: &str| records.get(name).is_some_and(|r| r.state == state);
    for op in plan.operations.iter().filter(|o| !is(&o.id, "Done") && !is(&o.id, "Cancelled")) {
        if let Some(gone) = op.after.iter().find(|p| is(p, "Cancelled")) {
            let name = &op.id;
            return Err(format!(
                "'{name}' waits for '{gone}', which is Cancelled: change its operation file or cancel '{name}'"
            ));
        }
    }
    Ok(())
}

/// Fill in the files of each record that an older driver wrote without them, or stop: nothing would protect them.
pub(crate) fn fill_in_held_files(repo: &Path, plan: &Plan, records: &mut Records) -> Result<(), String> {
    for (name, r) in records.iter_mut().filter(|(_, r)| r.base.is_some() && r.held.is_none()) {
        match plan.get(name) {
            Some(op) => r.held = Some(Files::of(op)),
            None if r.state == "Cancelled" || is_merged(repo, r, &plan.commit) => {}
            None => {
                return Err(format!(
                    "the operation '{name}' started, and its file is no longer in the plan: put it back"
                ))
            }
        }
    }
    Ok(())
}

/// Stop each session and gate that an earlier run left when it crashed. The result of a session never counts, because a
/// new session gets a new result file.
pub(crate) fn stop_old_processes(writes: &mut OwnWrites, records: &mut Records) -> Result<(), String> {
    for (name, record) in records.iter_mut() {
        let Some(mark) = &record.running else { continue };
        if stop_marked(mark)? {
            writes.log(
                &json!({ "type": "old-process-stopped", "operation": name, "phase": record.phase, "time": now() }),
            )?;
        }
        record.running = None;
        writes.store(record)?;
    }
    Ok(())
}

/// Remove the worktree of each Cancelled operation. Its branch stays in git, so finished work stays in the history. The
/// record names the worktree until it is gone, so the next command finishes this after a crash.
pub(crate) fn remove_worktrees_of_cancelled(writes: &mut OwnWrites, records: &mut Records) -> Result<(), String> {
    for record in records.values_mut().filter(|r| r.state == "Cancelled") {
        let Some(worktree) = &record.worktree else { continue };
        remove_worktree_directory(writes.repo(), Path::new(worktree))?;
        record.worktree = None;
        writes.store(record)?;
    }
    Ok(())
}

/// The gate files come from the working tree, and the scripts and controls that they name come from a commit. So a gate that
/// nobody committed can only fail, after the sessions did their work.
fn refuse_gates_outside_the_commit(repo: &Path, config: &Config, commit: &str) -> Result<(), String> {
    for gate in &config.gates {
        let file = format!(".pdd/gates/{}", gate.path.file_name().unwrap_or_default().to_string_lossy());
        if entry_type(repo, commit, &file)?.is_none() {
            return Err(format!("{file} is not in the commit HEAD: commit pdd.toml and .pdd/ first"));
        }
    }
    Ok(())
}

/// What a run may work on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Only<'a> {
    Everything,
    Operation(&'a str),
    Unit(&'a str),
}

fn run(repo: &Path, config: &Config, only: Only, s: &Settings) -> Result<PlanEnd, String> {
    // The session and the gates run in other directories, so every path that they get must be absolute.
    let repo = &fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    let plan = read_plan(repo)?;
    match only {
        Only::Operation(name) if plan.get(name).is_none() => {
            let missing = format!("plan/operations/{name}.toml is not in the commit HEAD");
            return Err(format!("{missing}: write the operation file and commit it"));
        }
        _ => {}
    }
    refuse_gates_outside_the_commit(repo, config, &plan.commit)?;
    fs::create_dir_all(repo.join("plan")).map_err(|e| e.to_string())?;
    let _lock = Lock::take(repo)?;
    check_log(repo)?;
    let mut records = load_records(repo)?;
    let kinds = check(config).map_err(|ps: Vec<Problem>| {
        ps.iter().map(|p| format!("{}: {}", p.file, p.reason)).collect::<Vec<_>>().join("; ")
    })?;
    fill_in_held_files(repo, &plan, &mut records)?;
    check_operations(repo, &plan, &kinds, &mut records)?;
    refuse_waits_for_cancelled(&plan, &records)?;
    let mut writes = OwnWrites::open(repo)?;
    stop_old_processes(&mut writes, &mut records)?;
    give_up_old_requests(repo)?;
    remove_worktrees_of_cancelled(&mut writes, &mut records)?;
    // Answers that an earlier run did not take.
    let answers = take_left_answers(&mut writes, &mut records, || OwnerRules::read(&config.project))?;
    let units = units::read_units(repo, &plan, only, &kinds)?;
    let is_chosen = |o: &&Operation| match only {
        Only::Everything => true,
        Only::Operation(name) => name == o.id || is_above(&records, name, &o.id),
        Only::Unit(_) => false,
    };
    let chosen: Vec<_> = plan.operations.iter().filter(is_chosen).collect();
    // Without a session, a run needs no agent file. It can still say what waits for the owner.
    let is = |o: &Operation, states: &[&str]| states.contains(&records[&o.id].state.as_str());
    let may_work = |o: &&&Operation| {
        !is(o, &["Done", "Cancelled", "Blocked"]) && {
            // A repaired task can drop its repairs at the start of this run, so it counts also when it waits for them.
            base_of_new_tasks(&records[&o.id]).is_some()
                || start_of(repo, &records, &o.id, &plan.commit)
                    .unwrap_or_else(|| Some(plan.commit.clone()))
                    .is_some_and(|start| all_finished(repo, &plan, &records, o, &start))
        }
    };
    // While something runs, an answer can come for a blocked one.
    let works = chosen.iter().any(|o| may_work(&o));
    let needed = chosen.iter().filter(|o| works && (may_work(o) || is(o, &["Blocked"])));
    let of_units = units.values().filter(|u| u.end.is_none()).flat_map(|_| Position::ALL.map(|p| p.name().to_string()));
    let positions = needed.map(|o| o.position.clone()).chain(of_units);
    let agents = AgentFiles::read(repo, &plan.commit, &s.worker_command, positions)?;
    writes.watch(&agents.outside)?;
    let mut run = Run {
        config,
        s,
        limit: config.project.pool.sessions,
        agents,
        doing: chosen.iter().map(|o| (o.id.clone(), Doing::Nothing)).collect(),
        plan,
        records,
        live: Live::new(),
        writes,
        closed: None,
        answers,
        units,
        decisions: vec![],
        kinds,
        stuck_now: BTreeMap::new(),
        planning: BTreeMap::new(),
    };
    run.drop_outdated_work()?;
    run.reserve_for_reopened()?;
    run.go();
    run.ends(only == Only::Everything)
}

/// Run every operation of the plan that may start, until nothing runs and nothing can start.
pub fn run_plan(repo: &Path, config: &Config, s: &Settings) -> Result<PlanEnd, String> {
    run(repo, config, Only::Everything, s)
}

/// Run the steps of one unit, until it waits for the owner or cannot go on.
pub fn run_unit(repo: &Path, config: &Config, unit: &str, s: &Settings) -> Result<PlanEnd, String> {
    run(repo, config, Only::Unit(unit), s)
}

/// Run one operation of the plan until it is Done, Blocked or Cancelled, or the driver must stop. A stored record is
/// picked up where it stopped. An operation that has to wait does not start.
pub fn run_operation(repo: &Path, config: &Config, operation: &str, s: &Settings) -> Result<RunEnd, String> {
    if !valid_operation(operation) {
        return Err(format!("the operation id '{operation}' must be letters, digits, '-', '_' and '.' only"));
    }
    match run(repo, config, Only::Operation(operation), s)?.operations.pop() {
        Some((_, RunEnd::Failed(why))) => Err(why),
        Some((_, end)) => Ok(end),
        None => Err("the run lost its operation".into()),
    }
}
