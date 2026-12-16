// Exec implementation of the operation state machine. Verus checks it against the statements s01 to s10 (s01 frozen,
// s02 to s10 provisional, as of decision 0003).
use vstd::prelude::*;
use crate::machine::spec::*;
use crate::statements::*;

verus! {

/// Where a block routes, from the block count before the step.
fn route(blocks_before: u8) -> (t: RouteTarget)
    ensures
        t == (if blocks_before == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }),
{
    if blocks_before == 0 {
        RouteTarget::Orchestrator
    } else {
        RouteTarget::NextQuestionnaireSecondBlock
    }
}

/// The block count after one more block; it saturates at 255.
fn next_blocks(blocks: u8) -> (n: u8)
    ensures
        n == (if blocks < 255 { blocks + 1 } else { 255 }),
{
    if blocks < 255 {
        blocks + 1
    } else {
        255
    }
}

/// An error, or a block: enter Blocked with the retry count kept, and route the event.
fn blocked(retries_left: u8, blocks: u8) -> (r: StepResult)
    ensures
        r.op.state == OpState::Blocked,
        r.op.retries_left == retries_left,
        r.op.blocks == (if blocks < 255 { blocks + 1 } else { 255 }),
        r.action == (Action::RouteEvent { target: (if blocks == 0 { RouteTarget::Orchestrator } else { RouteTarget::NextQuestionnaireSecondBlock }) }),
{
    StepResult {
        op: Op { state: OpState::Blocked, retries_left, blocks: next_blocks(blocks) },
        action: Action::RouteEvent { target: route(blocks) },
    }
}

/// A new state with both counters kept.
fn moved(s: OpState, retries_left: u8, blocks: u8, action: Action) -> (r: StepResult)
    ensures
        r.op.state == s,
        r.op.retries_left == retries_left,
        r.op.blocks == blocks,
        r.action == action,
{
    StepResult { op: Op { state: s, retries_left, blocks }, action }
}

/// One step of the operation state machine.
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
    let retries = op.retries_left;
    let blocks = op.blocks;
    match ev {
        Event::RepairRemovesNode => match op.state {
            OpState::Cancelled => StepResult { op, action: Action::Rejected },
            _ => moved(OpState::Cancelled, retries, blocks, Action::StopSessionDeleteWorktree),
        },
        _ => match op.state {
            OpState::Cancelled => StepResult { op, action: Action::Rejected },
            OpState::Done => match ev {
                Event::UpstreamStatementReopens => moved(OpState::Planned, retries, 0, Action::MarkWorkForRedo),
                _ => StepResult { op, action: Action::Rejected },
            },
            OpState::Planned => match ev {
                Event::PredecessorFinished => if f.all_predecessors_done {
                    moved(OpState::Ready, retries, blocks, Action::AddToReadySet)
                } else {
                    StepResult { op, action: Action::Rejected }
                },
                _ => blocked(retries, blocks),
            },
            OpState::Ready => match ev {
                Event::SlotAssigned => if f.free_capacity {
                    moved(OpState::Running, retries, blocks, Action::CreateWorktreeAndStartSession)
                } else {
                    blocked(retries, blocks)
                },
                _ => blocked(retries, blocks),
            },
            OpState::Running => match ev {
                Event::ResultFileWritten => if f.schema_valid {
                    moved(OpState::Gating, retries, blocks, Action::PushBranchStartCiAndReviewer)
                } else {
                    blocked(retries, blocks)
                },
                Event::NeedInfo => blocked(retries, blocks),
                Event::TimeoutOrBudgetSpent => StepResult {
                    op: Op { state: OpState::Blocked, retries_left: retries, blocks: next_blocks(blocks) },
                    action: Action::StopSessionKeepWorktreeAndRoute { target: route(blocks) },
                },
                _ => blocked(retries, blocks),
            },
            OpState::Gating => match ev {
                Event::AllGatesPass => if f.every_finding_disposed {
                    moved(OpState::Done, retries, blocks, Action::MergeReleaseSuccessorsResolve)
                } else {
                    blocked(retries, blocks)
                },
                Event::GateFails => if retries > 0 {
                    moved(OpState::Ready, retries - 1, blocks, Action::AttachFailureLogToNextBrief)
                } else {
                    StepResult {
                        op: Op { state: OpState::Blocked, retries_left: 0, blocks: next_blocks(blocks) },
                        action: Action::RouteEventAndAskForSplit { target: route(blocks) },
                    }
                },
                _ => blocked(retries, blocks),
            },
            OpState::Blocked => match ev {
                Event::AnswerOrRepairApplied => if f.repair_valid {
                    moved(OpState::Ready, retries, 0, Action::Resolve)
                } else {
                    blocked(retries, blocks)
                },
                _ => blocked(retries, blocks),
            },
        },
    }
}

} // verus!
