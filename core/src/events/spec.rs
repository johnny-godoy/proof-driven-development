//! Spec of the event filter (unit 4), third round.
//!
//! Source: docs/method.md at commit f0cddff61fa0960351b840cf38e5a6e3c682df2e, section "Running it on Claude Code",
//! last bullet of "Events that no row expects": "The machine cannot tell a late copy of an event from a new one where
//! its row applies. So the driver tags each event with the session or CI run it comes from, and drops an event from an
//! older session or CI run before it reaches the state machine." The table of the same section gives each row's driver
//! action, and so the sources that each step starts ("start a session with the brief", "start CI and the reviewer").
//! Accepted proposal 0009, row "An event from an older session or CI run never reaches `step`", and step 5 of the first
//! slice: "Each event carries the session or CI run it comes from. The driver drops an event from an older session or
//! run, then calls `step`".
//! Decision 0008 (decisions/0008-event-filter.md) gives the owner's answers to the open choices of this unit, and
//! ranks above the method where they conflict.
//! Findings of the first review (F1 to F8) and of the second review (G1 to G8) are cited as "F1", "G1" and so on;
//! both lists are in reports/2026-12-20-unit4.md.
//!
//! The reading of this spec: number the phases of an operation.
//! - A phase is the time between two steps that act. A step acts when its action is not `Rejected`: the machine moved
//!   the operation, or it routed an error. Every step that acts ends the live phase and opens the next one, decided in
//!   the core from the step's action (G1), not by the driver from the new state.
//! - A step that is ignored (`Rejected`: "the operation stays exactly as it is and the driver does nothing") starts no
//!   source and ends none, so the phase stays (G1).
//! - Every source that a step's driver action starts gets the number of the phase that the step opens: the worker
//!   session and its timers (row 2), the gate run, CI or local, and the reviewer (row 3, F1, F3), and the orchestrator
//!   or the questionnaire entry that a block goes to (rows 4, 5, 8 and every error, F4). All sources that one step
//!   starts share the number, so several sources are live at once (F1).
//! - Each event carries the phase number of the source it comes from (`Tag`). An event that comes from no session or
//!   CI run of this operation ("A predecessor finishes", "The schedule assigns a slot", "An upstream statement
//!   reopens", a removal by a repair made for another operation) carries the phase that was live when the driver
//!   recorded it (decision 0008, see `Tag`).
//! - An event whose phase is not the live one is "from an older session or CI run" and drops. So every late copy
//!   drops, whatever its event (G2, G4, G5); no event is exempt.
//!
//! Why "phase" and not "attempt" (G8): the method's attempt runs until a redo ("An attempt ends at a redo") and holds
//! returns to Ready; unit 1 reads it so (`reachable_in_attempt`). A phase is shorter: one method attempt holds one or
//! more phases, a return to Ready or an answer opens a new phase inside the same attempt, and a redo opens a new phase
//! and a new attempt at once. Phase numbers never go back, so no phase spans two attempts.
//!
//! Why this reading and not one number per session or CI run: the table starts two sources at once ("Push the
//! branch, start CI and the reviewer"), so "older" cannot mean "started before the newest source" (F1). What makes a
//! session or CI run older is that a later step acted, and the situation that the source answered is over.
//!
//! How the driver uses the spec: for each event it calls `spec_filtered_step` with the operation's filter, the
//! operation, the event's tag, the event and the facts. `Dropped` and `Refused` carry no step result, so the driver has
//! nothing to apply. `Stepped` gives the step result and the new filter in one value: the driver stores both together
//! and does what the action asks, and starts each new source with the new filter's phase.
//!
//! Driver duties that the core cannot check:
//! - G6, the filter survives a restart: the driver stores the filter with the operation, or rebuilds it by replaying
//!   the recorded events with their tags through `spec_filtered_step`, so that "a crash or a context compaction loses
//!   nothing". A filter that starts again at phase 0 after a restart would let events of old phases through.
//! - G7, facts from the live phase only: the driver computes each guard fact only from data of the live phase: the
//!   schema check from the result file of the live phase's session, "Every review finding has a disposition" from the
//!   reviewer of the live phase, "Repair valid" from the repair that the stepped event carries, "All predecessors Done"
//!   and "The position has free capacity" from the plan as it is now. The filter covers events, not the data behind
//!   the facts.
//! - Tags: a source started by a step gets the new filter's phase, and the driver puts that phase on every event of
//!   that source, also when it records the event later. An event from no source of this operation gets the live phase
//!   when it is first recorded, and a copy of a recorded event keeps the tag it was recorded with. The driver steps the
//!   events of one operation one at a time, each right after it records it, so a fresh event of that kind is stepped
//!   in the phase it was tagged in.
//!
//! Further driver duties, from the third review (H1 to H9 in reports/2026-12-20-unit4.md):
//! - H1, no merge without a review: the driver steps "All gates pass" only after the reviewer of the live phase wrote
//!   a valid result; a reviewer that failed or ran out of time makes "Every review finding has a disposition" false.
//! - H2, a copy is told by identity: each event that no source of the operation sent has an identity (the reopened
//!   statement and its reopen count, the schedule revision of a slot assignment), and the driver records an event
//!   with a known identity as a copy, with its first tag. A slot assignment carries the phase that the schedule was
//!   solved in, not the phase it is recorded in.
//! - H3, closed phases stop: when a step closes a phase, the driver stops every source of that phase, and the phase
//!   is part of each source's worktree, result file path, brief and CI run, so that data of an old source cannot pass
//!   for data of the live one.
//! - H4, restart order: the driver stores the new filter and the step result before it does what the action asks,
//!   replays recorded facts (not facts computed again) when it rebuilds a filter, and makes the last stored action
//!   safe to do twice.
//! - H5, one event per result: the driver derives exactly one machine event from each result file or gate result,
//!   with a need-info event before "Result file written", and the first failing gate for a CI run (decision 0008).
//! - H6, repairs across operations: the driver sends the events that a repair makes for other operations only after
//!   the repair's own event stepped with "Repair valid" true.
//! - H7, a dead orchestrator: an orchestrator whose block was superseded or that ran out of time is stopped, and the
//!   driver tells the owner; its question is not lost silently.
//! - H8, after a redo: the driver sends a fresh "A predecessor finishes" in the new phase when every predecessor is
//!   already Done, so the operation does not stay Planned.
//! - H9, one operation per tag: a tag names no operation, so the driver routes each event to the operation of its
//!   source, and keeps one filter per operation. In the first slice, `plan/pending.jsonl` plays the role of the
//!   questionnaire entry, and its answer carries the phase that the block opened.
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;

/// What the driver keeps per operation to tell a live event from a late one: the number of the live phase.
/// A new operation starts at phase 0 (`first_filter`). Every value names a real phase, so no value can hold a kind
/// and a number that disagree (F7).
///
/// Decision 0008: phase numbers count per operation, from 0, and never go back, not at a repair and not at a redo (F5).
/// The source does not say how "older" is told; numbers that only grow make "older" the same as "a smaller number", and
/// the core never gives a number twice (F6).
pub struct Filter {
    pub phase: u32,
}

/// The tag that the driver puts on each event: the phase of the source it comes from. "the driver tags each event
/// with the session or CI run it comes from"
///
/// There is one kind of tag, so no event can carry a tag of a kind that does not fit it (G2), and no event is exempt
/// from the filter: a late "Result file written" or "A gate fails" drops like any other.
///
/// Decision 0008: the source names no session or CI run for "A predecessor finishes", "The schedule assigns a slot",
/// "An upstream statement reopens" and a removal by a repair made for another operation. Read: each carries the phase
/// that was live when the driver first recorded it, so a copy from before a later step drops (F2, third case; G5).
/// Decision 0008: "Answer or repair applied" and "A repair removes the node" from the orchestrator of this operation
/// carry the orchestrator's phase, the phase that the block opened (F4, G4). An answer from the human channel carries
/// the phase of the questionnaire entry, which the block opened too.
pub struct Tag {
    pub phase: u32,
}

/// Why the core refuses an event.
pub enum Refusal {
    /// The tag names a phase after the live one. The core never gave that number, so no source has it (F7).
    PhaseNeverGiven,
    /// The step acts, and the live phase is `u32::MAX`: the core would have to give a number twice (F6). The driver
    /// stops the operation.
    NoNextPhaseNumber,
}

/// What the core does with one event.
pub enum FilteredStep {
    /// The tag names an older phase: "drops an event from an older session or CI run before it reaches the state
    /// machine". No step result, and the filter stays.
    Dropped,
    /// The core refuses the event. No step result, and the filter stays.
    Refused { reason: Refusal },
    /// The event reached `spec_step`: its result, and the filter after it, in one value (G1).
    Stepped { result: StepResult, filter: Filter },
}

/// The filter of a new operation.
pub open spec fn first_filter() -> Filter {
    Filter { phase: 0 }
}

/// The filter after a step with the action `action`, or `None` when the core refuses to give a number twice.
///
/// - `Rejected` (the step is ignored): the phase stays (G1).
/// - Any other action (the step acts, an error included): the next phase opens. A slot assignment whose guard fails is
///   an error and acts, so it uses up its phase (G3); Blocked to Blocked on a failed guard opens a new phase (G1).
/// - At `u32::MAX` a step that acts has no next number: `None` (F6).
///
/// Decision 0008: the change is decided from the action alone. The event adds nothing: every step that acts ends the
/// situation that the live sources answered, whatever its event.
pub open spec fn spec_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if action is Rejected {
        Some(filter)
    } else if filter.phase < u32::MAX {
        Some(Filter { phase: (filter.phase + 1) as u32 })
    } else {
        None
    }
}

/// Applies the filter and the step together, so that "an event from an older session or CI run never reaches `step`"
/// is a property of the core, and the filter changes in the same call as the step (G1).
///
/// - A tag before the live phase: `Dropped`. `spec_step` is not called.
/// - A tag after the live phase: `Refused { PhaseNeverGiven }` (F7).
/// - A tag of the live phase: `spec_step` is called. When the step acts at phase `u32::MAX`,
///   `Refused { NoNextPhaseNumber }` and the step is not applied (F6). Otherwise `Stepped` with the step result and
///   `spec_phase_after` of its action.
///
/// Decision 0008: a tag after the live phase is refused, not dropped. "Older" does not cover it, and only a driver
/// fault can make it.
/// Decision 0008: a CI run that is restarted with the same id inside one phase gives two result sets with one tag
/// (F8). Every result of a gate run on Gating acts ("All gates pass" goes to Done or, with its guard false, to
/// Blocked; "A gate fails" goes to Ready or Blocked), so the first result set to reach opens a new phase and the
/// second drops. Restarting a CI run is not a driver action of the table; the owner chose that the first set decides.
pub open spec fn spec_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    if tag.phase < filter.phase {
        FilteredStep::Dropped
    } else if tag.phase > filter.phase {
        FilteredStep::Refused { reason: Refusal::PhaseNeverGiven }
    } else {
        let r = spec_step(op, ev, f);
        match spec_phase_after(filter, r.action) {
            Some(next) => FilteredStep::Stepped { result: r, filter: next },
            None => FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber },
        }
    }
}

/// An operation with the given state and counters (a short form for the golden cases).
pub open spec fn op_in(state: OpState, retries_left: u8, blocks: u8) -> Op {
    Op { state: state, retries_left: retries_left, blocks: blocks }
}

// ---- Golden cases: spec_phase_after ----

// "Ignored means the operation stays exactly as it is and the driver does nothing": an ignored step keeps the phase.
proof fn golden_ignored_step_keeps_phase() {
    assert(spec_phase_after(Filter { phase: 4 }, Action::Rejected) == Some(Filter { phase: 4 }));
}

// Row "Ready | The schedule assigns a slot | Running | Create the worktree, start a session with the brief": the step
// acts and opens the next phase, the phase of the new session.
proof fn golden_acting_step_opens_next_phase() {
    assert(spec_phase_after(Filter { phase: 4 }, Action::CreateWorktreeAndStartSession) == Some(Filter { phase: 5 }));
}

// "A failed guard in any other row is an error: the operation goes to Blocked and the event routes like a need-info
// event": an error acts and opens the next phase (G1, G3).
proof fn golden_error_opens_next_phase() {
    assert(spec_phase_after(Filter { phase: 4 }, Action::RouteEvent { target: RouteTarget::Orchestrator })
        == Some(Filter { phase: 5 }));
}

// F6: "The core, not the driver, should refuse to give a number twice." At u32::MAX a step that acts has no next
// number.
proof fn golden_no_phase_number_after_max() {
    assert(spec_phase_after(Filter { phase: u32::MAX }, Action::MarkWorkForRedo) == None::<Filter>);
}

// F6: an ignored step needs no new number, so it is not refused at u32::MAX.
proof fn golden_ignored_step_at_max_keeps_phase() {
    assert(spec_phase_after(Filter { phase: u32::MAX }, Action::Rejected) == Some(Filter { phase: u32::MAX }));
}

// ---- Golden cases: spec_filtered_step ----

// "the driver tags each event with the session or CI run it comes from": an event of the live phase reaches
// `spec_step`, and the step result and the new filter come together.
proof fn golden_event_of_live_phase_steps() {
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Ready, 2, 0), Tag { phase: 3 },
        Event::SlotAssigned, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Running, 2, 0), action: Action::CreateWorktreeAndStartSession },
            filter: Filter { phase: 4 },
        });
}

// "drops an event from an older session or CI run before it reaches the state machine".
proof fn golden_event_of_older_phase_drops() {
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Running, 2, 0), Tag { phase: 2 },
        Event::ResultFileWritten, all_true()) == FilteredStep::Dropped);
}

// F7: "let an event from a source that never started through". A tag after the live phase is refused.
proof fn golden_event_of_phase_never_given_is_refused() {
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Running, 2, 0), Tag { phase: 4 },
        Event::ResultFileWritten, all_true())
        == FilteredStep::Refused { reason: Refusal::PhaseNeverGiven });
}

// F6: a step that acts at phase u32::MAX is refused, with no step result.
proof fn golden_acting_step_at_max_is_refused() {
    assert(spec_filtered_step(Filter { phase: u32::MAX }, op_in(OpState::Gating, 1, 0), Tag { phase: u32::MAX },
        Event::GateFails, all_true())
        == FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber });
}

// F6: an ignored step at phase u32::MAX still steps, and the phase stays. "A timeout on a Blocked operation is
// ignored".
proof fn golden_ignored_step_at_max_steps() {
    assert(spec_filtered_step(Filter { phase: u32::MAX }, op_in(OpState::Blocked, 1, 1), Tag { phase: u32::MAX },
        Event::TimeoutOrBudgetSpent, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Blocked, 1, 1), action: Action::Rejected },
            filter: Filter { phase: u32::MAX },
        });
}

// Method example: "a second 'a gate fails' from the same CI run, after the operation went back to Ready, is ignored".
// The first one returned the operation to Ready and opened phase 6, so the copy, tagged 5, drops before the machine.
proof fn golden_second_gate_fails_after_ready_drops() {
    assert(spec_filtered_step(Filter { phase: 5 }, op_in(OpState::Gating, 2, 0), Tag { phase: 5 },
        Event::GateFails, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Ready, 1, 0), action: Action::AttachFailureLogToNextBrief },
            filter: Filter { phase: 6 },
        });
    assert(spec_filtered_step(Filter { phase: 6 }, op_in(OpState::Ready, 1, 0), Tag { phase: 5 },
        Event::GateFails, all_true()) == FilteredStep::Dropped);
}

// Method example: "A timeout on a Blocked operation is ignored". The timeout of the worker session (phase 2) drops
// once the need-info event opened phase 3.
proof fn golden_timeout_of_session_after_block_drops() {
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 2 },
        Event::TimeoutOrBudgetSpent, all_true()) == FilteredStep::Dropped);
}

// ---- Golden cases: the first review (F1 to F8) ----

// F1: "On 'Running | Result file written' the driver pushes the branch and starts CI and the reviewer at once." The
// step opens phase 5, both sources get it, and the CI run's "All gates pass" reaches; the guard reads the reviewer's
// findings of the same phase.
proof fn golden_f1_ci_run_and_reviewer_share_phase() {
    assert(spec_filtered_step(Filter { phase: 4 }, op_in(OpState::Running, 2, 0), Tag { phase: 4 },
        Event::ResultFileWritten, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Gating, 2, 0), action: Action::PushBranchStartCiAndReviewer },
            filter: Filter { phase: 5 },
        });
    assert(spec_filtered_step(Filter { phase: 5 }, op_in(OpState::Gating, 2, 0), Tag { phase: 5 },
        Event::AllGatesPass, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Done, 2, 0), action: Action::MergeReleaseSuccessorsResolve },
            filter: Filter { phase: 6 },
        });
}

// F2, first case: "a late timeout of session 1 reaches the operation while session 3 runs, and blocks it". Session 1
// has an older phase, so its timeout drops.
proof fn golden_f2_late_timeout_of_earlier_session_drops() {
    assert(spec_filtered_step(Filter { phase: 9 }, op_in(OpState::Running, 0, 0), Tag { phase: 1 },
        Event::TimeoutOrBudgetSpent, all_true()) == FilteredStep::Dropped);
}

// F2, second case: "a duplicate 'Answer applied' for block 1 reaches the operation while it is Blocked for block 2".
// The invalid answer to block 1 (phase 3) is an error, opens phase 4 for block 2, and its copy drops.
proof fn golden_f2_duplicate_answer_to_earlier_block_drops() {
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 3 },
        Event::AnswerOrRepairApplied, all_false())
        == FilteredStep::Stepped {
            result: StepResult {
                op: op_in(OpState::Blocked, 2, 2),
                action: Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock },
            },
            filter: Filter { phase: 4 },
        });
    assert(spec_filtered_step(Filter { phase: 4 }, op_in(OpState::Blocked, 2, 2), Tag { phase: 3 },
        Event::AnswerOrRepairApplied, all_true()) == FilteredStep::Dropped);
}

// F2, third case: "a duplicate 'The schedule assigns a slot' from before a retry starts a session outside the
// schedule". The copy was recorded in phase 1; the retry made the phase 4, so it drops.
proof fn golden_f2_slot_assignment_from_before_retry_drops() {
    assert(spec_filtered_step(Filter { phase: 4 }, op_in(OpState::Ready, 1, 0), Tag { phase: 1 },
        Event::SlotAssigned, all_true()) == FilteredStep::Dropped);
}

// F3: "It is open whether a local run of the gates counts as a CI run." A local gate run gets the phase of the step
// that started it, like a CI run: the one of the live phase reaches, one of an older phase drops.
proof fn golden_f3_local_gate_run_is_tagged_like_ci_run() {
    assert(spec_filtered_step(Filter { phase: 2 }, op_in(OpState::Gating, 1, 0), Tag { phase: 2 },
        Event::GateFails, all_true()) is Stepped);
    assert(spec_filtered_step(Filter { phase: 2 }, op_in(OpState::Gating, 1, 0), Tag { phase: 1 },
        Event::GateFails, all_true()) == FilteredStep::Dropped);
}

// F4: "The orchestrator is a session the driver starts." The orchestrator started for the block in phase 7 answers
// with phase 7 and reaches; an orchestrator from an older block drops.
proof fn golden_f4_orchestrator_answers_with_its_phase() {
    assert(spec_filtered_step(Filter { phase: 7 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 7 },
        Event::AnswerOrRepairApplied, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Ready, 2, 0), action: Action::Resolve },
            filter: Filter { phase: 8 },
        });
    assert(spec_filtered_step(Filter { phase: 7 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 5 },
        Event::AnswerOrRepairApplied, all_true()) == FilteredStep::Dropped);
}

// F5: "nothing in its interface shows a redo." The redo is a step ("Done | An upstream statement reopens | Planned |
// Mark the work for redo"); it opens the next phase, the count goes on, and events from before the redo drop.
proof fn golden_f5_redo_opens_next_phase_and_numbers_go_on() {
    assert(spec_filtered_step(Filter { phase: 6 }, op_in(OpState::Done, 1, 1), Tag { phase: 6 },
        Event::UpstreamStatementReopens, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Planned, 1, 0), action: Action::MarkWorkForRedo },
            filter: Filter { phase: 7 },
        });
    assert(spec_filtered_step(Filter { phase: 7 }, op_in(OpState::Planned, 1, 0), Tag { phase: 5 },
        Event::AllGatesPass, all_true()) == FilteredStep::Dropped);
}

// F6: "At u32::MAX the first spec gave the next source the same number as the last." The core refuses the step that
// would need the next number, and an event of an older phase still drops.
proof fn golden_f6_no_phase_number_twice() {
    assert(spec_filtered_step(Filter { phase: u32::MAX }, op_in(OpState::Ready, 1, 0), Tag { phase: u32::MAX },
        Event::SlotAssigned, all_true())
        == FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber });
    assert(spec_filtered_step(Filter { phase: u32::MAX }, op_in(OpState::Ready, 1, 0), Tag { phase: 0 },
        Event::SlotAssigned, all_true()) == FilteredStep::Dropped);
}

// F7: "A record whose kind and number disagree ... let an event from a source that never started through." A tag has
// no kind; a new operation is at phase 0, and a tag of phase 1, from a source that never started, is refused.
proof fn golden_f7_tag_of_source_that_never_started_is_refused() {
    assert(spec_filtered_step(first_filter(), op_in(OpState::Planned, 2, 0), Tag { phase: 1 },
        Event::ResultFileWritten, all_true())
        == FilteredStep::Refused { reason: Refusal::PhaseNeverGiven });
}

// F8 (decision 0008, in spec_filtered_step): "A CI run that is restarted with the same id gives two result sets with
// one tag." The first set to reach acts and opens a new phase; the second set, with the same tag, drops.
proof fn golden_f8_second_result_set_of_restarted_ci_run_drops() {
    assert(spec_filtered_step(Filter { phase: 2 }, op_in(OpState::Gating, 1, 0), Tag { phase: 2 },
        Event::GateFails, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Ready, 0, 0), action: Action::AttachFailureLogToNextBrief },
            filter: Filter { phase: 3 },
        });
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Ready, 0, 0), Tag { phase: 2 },
        Event::AllGatesPass, all_true()) == FilteredStep::Dropped);
}

// ---- Golden cases: the second review (G1 to G8) ----

// G1: "a late event that the machine ignores while the operation is Blocked opens block 1, and the real answer,
// tagged block 0, drops forever". The orchestrator's own timeout reaches and is ignored ("A timeout on a Blocked
// operation is ignored"); the phase stays, and the real answer still reaches.
proof fn golden_g1_ignored_event_on_blocked_keeps_the_answer_live() {
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 3 },
        Event::TimeoutOrBudgetSpent, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Blocked, 2, 1), action: Action::Rejected },
            filter: Filter { phase: 3 },
        });
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 3 },
        Event::AnswerOrRepairApplied, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Ready, 2, 0), action: Action::Resolve },
            filter: Filter { phase: 4 },
        });
}

// G1: "on Running, a late 'A predecessor finishes' that the machine ignores asks for AttemptStarts and gets None".
// With the live phase it reaches, is ignored, and the filter stays; nothing is refused. A copy from an older phase
// drops.
proof fn golden_g1_ignored_event_on_running_keeps_phase() {
    assert(spec_filtered_step(Filter { phase: 5 }, op_in(OpState::Running, 2, 0), Tag { phase: 5 },
        Event::PredecessorFinished, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Running, 2, 0), action: Action::Rejected },
            filter: Filter { phase: 5 },
        });
    assert(spec_filtered_step(Filter { phase: 5 }, op_in(OpState::Running, 2, 0), Tag { phase: 1 },
        Event::PredecessorFinished, all_true()) == FilteredStep::Dropped);
}

// G1: "Blocked to Blocked on a failed guard (an error) never opens a new block." The error acts, so it opens a new
// phase, also at the block count limit 255, where the operation itself does not change.
proof fn golden_g1_blocked_to_blocked_error_opens_new_phase() {
    assert(spec_filtered_step(Filter { phase: 8 }, op_in(OpState::Blocked, 0, 255), Tag { phase: 8 },
        Event::AnswerOrRepairApplied, all_false())
        == FilteredStep::Stepped {
            result: StepResult {
                op: op_in(OpState::Blocked, 0, 255),
                action: Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock },
            },
            filter: Filter { phase: 9 },
        });
}

// G2: "If the driver tags 'Result file written' or 'A gate fails' as NoAttempt, it always reaches." A tag has one
// kind, so no event is exempt: both drop with an older phase.
proof fn golden_g2_no_event_is_exempt_from_the_filter() {
    assert(spec_filtered_step(Filter { phase: 4 }, op_in(OpState::Running, 2, 0), Tag { phase: 3 },
        Event::ResultFileWritten, all_true()) == FilteredStep::Dropped);
    assert(spec_filtered_step(Filter { phase: 4 }, op_in(OpState::Gating, 2, 0), Tag { phase: 3 },
        Event::GateFails, all_true()) == FilteredStep::Dropped);
}

// G3: "A slot assignment that reached the machine must use up its number even when its guard fails." The assignment
// with no free capacity is an error and opens phase 2; after the answer (phase 3), its duplicate, tagged 1, drops.
proof fn golden_g3_failed_slot_assignment_uses_up_its_phase() {
    assert(spec_filtered_step(Filter { phase: 1 }, op_in(OpState::Ready, 2, 0), Tag { phase: 1 },
        Event::SlotAssigned, all_false())
        == FilteredStep::Stepped {
            result: StepResult {
                op: op_in(OpState::Blocked, 2, 1),
                action: Action::RouteEvent { target: RouteTarget::Orchestrator },
            },
            filter: Filter { phase: 2 },
        });
    assert(spec_filtered_step(Filter { phase: 2 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 2 },
        Event::AnswerOrRepairApplied, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Ready, 2, 0), action: Action::Resolve },
            filter: Filter { phase: 3 },
        });
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Ready, 2, 0), Tag { phase: 1 },
        Event::SlotAssigned, all_true()) == FilteredStep::Dropped);
}

// G4: "'A repair removes the node' from an orchestrator started for block 0 can arrive after block 0 was answered and
// a new attempt runs, and cancels it." The orchestrator has the phase of its block (2); the answer and the new slot
// made the phase 4, so the removal drops and the session keeps running.
proof fn golden_g4_removal_from_orchestrator_of_answered_block_drops() {
    assert(spec_filtered_step(Filter { phase: 4 }, op_in(OpState::Running, 2, 0), Tag { phase: 2 },
        Event::RepairRemovesNode, all_true()) == FilteredStep::Dropped);
}

// G4: the same removal while its block is still live reaches and cancels ("Any state except Cancelled | A repair
// removes the node | Cancelled").
proof fn golden_g4_removal_from_orchestrator_of_live_block_cancels() {
    assert(spec_filtered_step(Filter { phase: 2 }, op_in(OpState::Blocked, 2, 1), Tag { phase: 2 },
        Event::RepairRemovesNode, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Cancelled, 2, 1), action: Action::StopSessionDeleteWorktree },
            filter: Filter { phase: 3 },
        });
}

// G5: "A late copy of 'An upstream statement reopens' that arrives after the redo reached Done again starts a second,
// pointless redo." The reopen was recorded in phase 6, when the operation was Done; the redo and the new run made the
// phase 11, Done again, so the copy drops.
proof fn golden_g5_late_reopen_after_redo_drops() {
    assert(spec_filtered_step(Filter { phase: 11 }, op_in(OpState::Done, 1, 0), Tag { phase: 6 },
        Event::UpstreamStatementReopens, all_true()) == FilteredStep::Dropped);
}

// G6 (driver duty): "a restart from NoneGiven gives attempt 0 again." A filter that restarts at phase 0 would step an
// event of phase 0; the stored filter (phase 3) drops it.
proof fn golden_g6_filter_restarted_at_zero_would_let_old_event_through() {
    assert(spec_filtered_step(first_filter(), op_in(OpState::Running, 2, 0), Tag { phase: 0 },
        Event::TimeoutOrBudgetSpent, all_true()) is Stepped);
    assert(spec_filtered_step(Filter { phase: 3 }, op_in(OpState::Running, 2, 0), Tag { phase: 0 },
        Event::TimeoutOrBudgetSpent, all_true()) == FilteredStep::Dropped);
}

// G7 (driver duty): "Guard facts ... are computed by the driver from data such as review findings, which the filter
// does not cover." The same event of the live phase goes to Done or to Blocked by the fact alone, so the fact must
// come from the live phase's reviewer.
proof fn golden_g7_facts_decide_the_step_of_a_live_event() {
    assert(spec_filtered_step(Filter { phase: 5 }, op_in(OpState::Gating, 2, 0), Tag { phase: 5 },
        Event::AllGatesPass, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Done, 2, 0), action: Action::MergeReleaseSuccessorsResolve },
            filter: Filter { phase: 6 },
        });
    assert(spec_filtered_step(Filter { phase: 5 }, op_in(OpState::Gating, 2, 0), Tag { phase: 5 },
        Event::AllGatesPass, all_false())
        == FilteredStep::Stepped {
            result: StepResult {
                op: op_in(OpState::Blocked, 2, 1),
                action: Action::RouteEvent { target: RouteTarget::Orchestrator },
            },
            filter: Filter { phase: 6 },
        });
}

// G8: "an attempt runs until a redo and includes returns to Ready." A return to Ready stays in the same method attempt
// (`reachable_in_attempt` from Gating to Ready) and opens a new phase; a redo leaves the attempt and opens a new phase
// too.
proof fn golden_g8_phase_is_shorter_than_attempt() {
    assert(reachable_in_attempt(OpState::Gating, OpState::Ready));
    assert(spec_filtered_step(Filter { phase: 2 }, op_in(OpState::Gating, 2, 0), Tag { phase: 2 },
        Event::GateFails, all_true())
        == FilteredStep::Stepped {
            result: StepResult { op: op_in(OpState::Ready, 1, 0), action: Action::AttachFailureLogToNextBrief },
            filter: Filter { phase: 3 },
        });
    assert(!reachable_in_attempt(OpState::Done, OpState::Planned));
    assert(spec_filtered_step(Filter { phase: 9 }, op_in(OpState::Done, 1, 0), Tag { phase: 9 },
        Event::UpstreamStatementReopens, all_true()) is Stepped);
}

} // verus!
