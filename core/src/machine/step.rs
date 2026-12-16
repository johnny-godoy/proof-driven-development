// Exec implementation of one step of the operation state machine.
use vstd::prelude::*;
use crate::machine::spec::*;
use crate::statements::*;

verus! {

/// Where a block routes, from the block count before the step (mirrors `route_for`).
fn route(blocks_before: u8) -> (t: RouteTarget)
    ensures t == route_for(blocks_before),
{
    if blocks_before == 0 {
        RouteTarget::Orchestrator
    } else {
        RouteTarget::NextQuestionnaireSecondBlock
    }
}

/// The operation after it enters Blocked (mirrors `enter_blocked`).
fn blocked(op: Op) -> (o: Op)
    ensures o == enter_blocked(op),
{
    let b = if op.blocks < 255 { op.blocks + 1 } else { 255u8 };
    Op { state: OpState::Blocked, retries_left: op.retries_left, blocks: b }
}

pub fn step(op: Op, ev: Event, f: Facts) -> (r: StepResult)
    ensures
        s01(op, ev, f, r),
        s02(op, ev, f, r),
        s03(op, ev, f, r),
        s04(op, ev, f, r),
        s05(op, ev, f, r),
        s06(op, ev, f, r),
        s07(op, ev, f, r),
        s08(op, ev, f, r),
        s09(op, ev, f, r),
        s10(op, ev, f, r),
{
    let rl = op.retries_left;
    let bl = op.blocks;
    match ev {
        Event::PredecessorFinished => match op.state {
            OpState::Planned if f.all_predecessors_done => StepResult {
                op: Op { state: OpState::Ready, retries_left: rl, blocks: bl },
                action: Action::AddToReadySet,
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::SlotAssigned => match op.state {
            OpState::Ready if f.free_capacity => StepResult {
                op: Op { state: OpState::Running, retries_left: rl, blocks: bl },
                action: Action::CreateWorktreeAndStartSession,
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::ResultFileWritten => match op.state {
            OpState::Running if f.schema_valid => StepResult {
                op: Op { state: OpState::Gating, retries_left: rl, blocks: bl },
                action: Action::PushBranchStartCiAndReviewer,
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::NeedInfo => match op.state {
            OpState::Running => StepResult {
                op: blocked(op),
                action: Action::RouteEvent { target: route(bl) },
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::TimeoutOrBudgetSpent => match op.state {
            OpState::Running => StepResult {
                op: blocked(op),
                action: Action::StopSessionKeepWorktreeAndRoute { target: route(bl) },
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::AllGatesPass => match op.state {
            OpState::Gating if f.every_finding_disposed => StepResult {
                op: Op { state: OpState::Done, retries_left: rl, blocks: bl },
                action: Action::MergeReleaseSuccessorsResolve,
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::GateFails => match op.state {
            OpState::Gating => if rl > 0 {
                StepResult {
                    op: Op { state: OpState::Ready, retries_left: rl - 1, blocks: bl },
                    action: Action::AttachFailureLogToNextBrief,
                }
            } else {
                StepResult {
                    op: blocked(op),
                    action: Action::RouteEventAndAskForSplit { target: route(bl) },
                }
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::AnswerOrRepairApplied => match op.state {
            OpState::Blocked if f.repair_valid => StepResult {
                op: Op { state: OpState::Ready, retries_left: rl, blocks: bl },
                action: Action::Resolve,
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::UpstreamStatementReopens => match op.state {
            OpState::Done => StepResult {
                op: Op { state: OpState::Planned, retries_left: rl, blocks: bl },
                action: Action::MarkWorkForRedo,
            },
            _ => StepResult { op, action: Action::Rejected },
        },
        Event::RepairRemovesNode => match op.state {
            OpState::Cancelled => StepResult { op, action: Action::Rejected },
            _ => StepResult {
                op: Op { state: OpState::Cancelled, retries_left: rl, blocks: bl },
                action: Action::StopSessionDeleteWorktree,
            },
        },
    }
}

} // verus!
