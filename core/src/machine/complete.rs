// Two whole-input facts about unit machine, checked by Verus.
//
// 1. The statements determine the spec: any output that satisfies s01 to s10 at an input is the spec's output there.
//    So every one-step mutant that differs from the spec at some input is rejected by some statement at that input,
//    and any implementation that ensures the statements equals spec_step on every input.
// 2. Proven equivalent mutants (docs/method.md, "Classify every mutant that the tests do not kill"). g92 is the
//    mechanical mutant drop-arm (drop the arm (OpState::Running, Event::NeedInfo)) of scripts/mutate_spec.py; it equals spec_step on every input, so it is not a
//    mutant.
use vstd::prelude::*;
use crate::machine::spec::*;
use crate::statements::*;

verus! {

proof fn statements_determine_spec(op: Op, ev: Event, f: Facts, out: StepResult)
    requires
        s01(op, ev, f, out) &&
        s02(op, ev, f, out) &&
        s03(op, ev, f, out) &&
        s04(op, ev, f, out) &&
        s05(op, ev, f, out) &&
        s06(op, ev, f, out) &&
        s07(op, ev, f, out) &&
        s08(op, ev, f, out) &&
        s09(op, ev, f, out) &&
        s10(op, ev, f, out),
    ensures
        out == spec_step(op, ev, f),
{
}

pub open spec fn mutant_g92(op: Op, ev: Event, f: Facts) -> StepResult {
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
        (OpState::Cancelled, _) => rejected(op),
        _ => error(op),
    }
}

proof fn g92_equivalent(op: Op, ev: Event, f: Facts)
    ensures mutant_g92(op, ev, f) == spec_step(op, ev, f),
{
}

} // verus!
