// Two whole-input facts about the operation state machine, checked by Verus.
//
// 1. The statements determine the spec: an output that satisfies all ten statements at an input is the spec's output
//    there. So every one-step mutant that differs from the spec at some input is rejected by some statement at that
//    input, and any implementation that ensures the statements equals spec_step on every input.
// 2. Proven equivalent mutants, if any (docs/method.md, "Classify every mutant that the tests do not kill"). Each is a
//    mechanical mutant of scripts/mutate_spec.py, copied here under its name, with a proof that it equals spec_step on
//    every input. scripts/run_mutants.py checks that each copy still matches the mutant it generates.
use vstd::prelude::*;
use crate::machine::spec::*;
use crate::statements::*;

verus! {

pub proof fn statements_determine_spec(op: Op, ev: Event, f: Facts, out: StepResult)
    requires
        planned_becomes_ready_when_predecessors_done(op, ev, f, out) &&
        ready_starts_running_when_capacity_free(op, ev, f, out) &&
        running_moves_to_gating_when_result_valid(op, ev, f, out) &&
        running_blocks_on_need_info_or_timeout(op, ev, f, out) &&
        unlisted_events_ignored_except_reopen_on_active_states(op, ev, f, out) &&
        gating_becomes_done_when_gates_pass(op, ev, f, out) &&
        failed_gate_retries_or_blocks(op, ev, f, out) &&
        blocked_returns_to_ready_on_valid_repair(op, ev, f, out) &&
        done_returns_to_planned_when_statement_reopens(op, ev, f, out) &&
        removal_cancels_any_live_operation(op, ev, f, out),
    ensures
        out == spec_step(op, ev, f),
{
}

// drop_row_done: drop the arm (OpState::Done, _). Without it, the test for a late or repeated event
// (decision 0004) still ignores every stray event there, because every event that a row applies on some state can
// be followed, within the attempt, by steps that reach this state.
pub open spec fn mutant_drop_row_done(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::PredecessorFinished) => if f.all_predecessors_done {
            StepResult { op: with_state(op, OpState::Ready), action: Action::AddToReadySet }
        } else {
            rejected(op)
        },
        (OpState::Ready, Event::SlotAssigned) => if f.free_capacity {
            StepResult { op: with_state(op, OpState::Running), action: Action::CreateWorktreeAndStartSession }
        } else {
            error(op)
        },
        (OpState::Running, Event::ResultFileWritten) => if f.schema_valid {
            StepResult { op: with_state(op, OpState::Gating), action: Action::PushBranchStartCiAndReviewer }
        } else {
            error(op)
        },
        (OpState::Running, Event::NeedInfo) => StepResult {
            op: enter_blocked(op),
            action: Action::RouteEvent { target: route_for(op.blocks) },
        },
        (OpState::Running, Event::TimeoutOrBudgetSpent) => StepResult {
            op: enter_blocked(op),
            action: Action::StopSessionKeepWorktreeAndRoute { target: route_for(op.blocks) },
        },
        (OpState::Gating, Event::AllGatesPass) => if f.every_finding_disposed {
            StepResult { op: with_state(op, OpState::Done), action: Action::MergeReleaseSuccessorsResolve }
        } else {
            error(op)
        },
        (OpState::Gating, Event::GateFails) => if op.retries_left > 0 {
            StepResult {
                op: Op { state: OpState::Ready, retries_left: (op.retries_left - 1) as u8, blocks: op.blocks },
                action: Action::AttachFailureLogToNextBrief,
            }
        } else {
            StepResult {
                op: enter_blocked(op),
                action: Action::RouteEventAndAskForSplit { target: route_for(op.blocks) },
            }
        },
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid {
            StepResult { op: with_state_reset_blocks(op, OpState::Ready), action: Action::Resolve }
        } else {
            error(op)
        },
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult {
            op: with_state_reset_blocks(op, OpState::Planned),
            action: Action::MarkWorkForRedo,
        },
        (_, Event::RepairRemovesNode) => if op.state is Cancelled {
            rejected(op)
        } else {
            StepResult { op: with_state(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree }
        },
        (OpState::Cancelled, _) => rejected(op),
        (OpState::Planned, _) => rejected(op),
        _ => if explained_by_earlier_step(op.state, ev) {
            rejected(op)
        } else {
            error(op)
        },
    }
}

proof fn drop_row_done_is_equivalent(op: Op, ev: Event, f: Facts)
    ensures mutant_drop_row_done(op, ev, f) == spec_step(op, ev, f),
{
}

// drop_row_cancelled: drop the arm (OpState::Cancelled, _). Without it, the test for a late or repeated event
// (decision 0004) still ignores every stray event there, because every event that a row applies on some state can
// be followed, within the attempt, by steps that reach this state.
pub open spec fn mutant_drop_row_cancelled(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::PredecessorFinished) => if f.all_predecessors_done {
            StepResult { op: with_state(op, OpState::Ready), action: Action::AddToReadySet }
        } else {
            rejected(op)
        },
        (OpState::Ready, Event::SlotAssigned) => if f.free_capacity {
            StepResult { op: with_state(op, OpState::Running), action: Action::CreateWorktreeAndStartSession }
        } else {
            error(op)
        },
        (OpState::Running, Event::ResultFileWritten) => if f.schema_valid {
            StepResult { op: with_state(op, OpState::Gating), action: Action::PushBranchStartCiAndReviewer }
        } else {
            error(op)
        },
        (OpState::Running, Event::NeedInfo) => StepResult {
            op: enter_blocked(op),
            action: Action::RouteEvent { target: route_for(op.blocks) },
        },
        (OpState::Running, Event::TimeoutOrBudgetSpent) => StepResult {
            op: enter_blocked(op),
            action: Action::StopSessionKeepWorktreeAndRoute { target: route_for(op.blocks) },
        },
        (OpState::Gating, Event::AllGatesPass) => if f.every_finding_disposed {
            StepResult { op: with_state(op, OpState::Done), action: Action::MergeReleaseSuccessorsResolve }
        } else {
            error(op)
        },
        (OpState::Gating, Event::GateFails) => if op.retries_left > 0 {
            StepResult {
                op: Op { state: OpState::Ready, retries_left: (op.retries_left - 1) as u8, blocks: op.blocks },
                action: Action::AttachFailureLogToNextBrief,
            }
        } else {
            StepResult {
                op: enter_blocked(op),
                action: Action::RouteEventAndAskForSplit { target: route_for(op.blocks) },
            }
        },
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid {
            StepResult { op: with_state_reset_blocks(op, OpState::Ready), action: Action::Resolve }
        } else {
            error(op)
        },
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult {
            op: with_state_reset_blocks(op, OpState::Planned),
            action: Action::MarkWorkForRedo,
        },
        (_, Event::RepairRemovesNode) => if op.state is Cancelled {
            rejected(op)
        } else {
            StepResult { op: with_state(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree }
        },
        (OpState::Done, _) => rejected(op),
        (OpState::Planned, _) => rejected(op),
        _ => if explained_by_earlier_step(op.state, ev) {
            rejected(op)
        } else {
            error(op)
        },
    }
}

proof fn drop_row_cancelled_is_equivalent(op: Op, ev: Event, f: Facts)
    ensures mutant_drop_row_cancelled(op, ev, f) == spec_step(op, ev, f),
{
}

} // verus!
