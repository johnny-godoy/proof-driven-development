// Proven equivalent mutants of unit machine (docs/method.md, "Classify every mutant that the tests do not kill").
// g74 is a mechanical mutant from scripts/mutate_spec.py (reject-moves: a rejected event moves the operation to Ready). The proof below shows that it equals
// spec_step on every input, so it is not a mutant.
use vstd::prelude::*;
use crate::machine::spec::*;

verus! {

pub open spec fn mutant_g74(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Planned, Event::PredecessorFinished) => if f.all_predecessors_done {
            StepResult { op: with_state(op, OpState::Ready), action: Action::AddToReadySet }
        } else {
            rejected(op)
        },
        (OpState::Ready, Event::SlotAssigned) => if f.free_capacity {
            StepResult { op: with_state(op, OpState::Running), action: Action::CreateWorktreeAndStartSession }
        } else {
            StepResult { op: with_state(op, OpState::Ready), action: Action::Rejected }
        },
        (OpState::Running, Event::ResultFileWritten) => if f.schema_valid {
            StepResult { op: with_state(op, OpState::Gating), action: Action::PushBranchStartCiAndReviewer }
        } else {
            rejected(op)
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
            rejected(op)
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
            StepResult { op: with_state(op, OpState::Ready), action: Action::Resolve }
        } else {
            rejected(op)
        },
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult {
            op: with_state(op, OpState::Planned),
            action: Action::MarkWorkForRedo,
        },
        (_, Event::RepairRemovesNode) => if op.state is Cancelled {
            rejected(op)
        } else {
            StepResult { op: with_state(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree }
        },
        _ => rejected(op),
    }
}

proof fn g74_equivalent(op: Op, ev: Event, f: Facts)
    ensures mutant_g74(op, ev, f) == spec_step(op, ev, f),
{
}

} // verus!
