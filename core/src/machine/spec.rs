// Spec of the operation state machine of pdd.
//
// Source: docs/method.md at 7836f0ca3d4d955d48b8042a19309c182eb93c96, lines 538-565 (the state table, the
// sentence under the diagram and the paragraph "Escalate after a fixed budget"), with the owner's answers Q1 and Q17 of decisions/0002-second-questionnaire.md applied
// where they rank above the method. Q2 (Done merges at once) agrees with the table's "Merge" action and changes
// nothing here. Q14 (the owner decides an ambiguous source) does not touch this machine.
use vstd::prelude::*;

verus! {

/// The state of one operation. Source: the diagram caption ("6 states, Cancelled omitted") and the table.
pub enum OpState {
    Planned,
    Ready,
    Running,
    Gating,
    Blocked,
    Done,
    Cancelled,
}

/// The event that the driver applies to one operation. One variant per "Event" cell of the table.
pub enum Event {
    /// "A predecessor finishes"
    PredecessorFinished,
    /// "The schedule assigns a slot"
    SlotAssigned,
    /// "Result file written"
    ResultFileWritten,
    /// "Need-info event"
    NeedInfo,
    /// "Timeout or budget spent"
    TimeoutOrBudgetSpent,
    /// "All gates pass"
    AllGatesPass,
    /// "A gate fails"
    GateFails,
    /// "Answer or repair applied"
    AnswerOrRepairApplied,
    /// "An upstream statement reopens"
    UpstreamStatementReopens,
    /// "A repair removes the node"
    RepairRemovesNode,
}

/// The facts that the guards read. The driver computes them outside this machine; the machine only reads them.
pub struct Facts {
    /// Guard "All predecessors Done"
    pub all_predecessors_done: bool,
    /// Guard "The position has free capacity"
    pub free_capacity: bool,
    /// Guard "Schema valid"
    pub schema_valid: bool,
    /// Guard "Every review finding has a disposition"
    pub every_finding_disposed: bool,
    /// Guard "Repair valid"
    pub repair_valid: bool,
}

/// One operation: its state and the two counters that the guards and the routing read.
pub struct Op {
    pub state: OpState,
    /// Guard "Retries left" is `retries_left > 0`; "No retries left" is `retries_left == 0`. The driver sets the
    /// start value from `pdd.toml` ("`pdd.toml` sets the number of retries for each kind of operation"), and each
    /// retry uses one ("Each retry starts a fresh session with the failure log").
    pub retries_left: u8,
    /// Number of times this operation has entered Blocked, for any reason ("If the same operation is blocked a
    /// second time", paragraph "Escalate after a fixed budget"). Q1 routing reads it: 0 before the step means "the
    /// first block of this operation".
    pub blocks: u8,
}

/// Where the driver routes a blocking event.
pub enum RouteTarget {
    /// "to the orchestrator on the first block of this operation"
    Orchestrator,
    /// "to a human on the second", as Q1 reads it: the driver adds the question to the next questionnaire, marked
    /// as a second block, and the orchestrator sends it, so only the orchestrator talks to humans.
    NextQuestionnaireSecondBlock,
}

/// The driver action of a step. One variant per "Driver action" cell, plus Rejected.
pub enum Action {
    /// "Add it to the solver's ready set"
    AddToReadySet,
    /// "Create the worktree, start a session with the brief"
    CreateWorktreeAndStartSession,
    /// "Push the branch, start CI and the reviewer"
    PushBranchStartCiAndReviewer,
    /// "Route the event: to the orchestrator on the first block of this operation, to a human on the second"
    RouteEvent { target: RouteTarget },
    /// "Stop the session, keep the worktree for inspection, and route the event as above"
    StopSessionKeepWorktreeAndRoute { target: RouteTarget },
    /// "Merge, release successors, re-solve". Q2: the merge to main is at once; batch approval only makes the
    /// freeze final, which is outside this machine.
    MergeReleaseSuccessorsResolve,
    /// "Attach the failure log to the next brief, with holdouts as a count only"
    AttachFailureLogToNextBrief,
    /// Row "Gating / A gate fails / No retries left": "Route the event ..." with Q17 applied: the retry budget is
    /// spent, so the driver also asks for a split.
    RouteEventAndAskForSplit { target: RouteTarget },
    /// "Re-solve"
    Resolve,
    /// "Mark the work for redo"
    MarkWorkForRedo,
    /// "Stop the session, delete the worktree"
    StopSessionDeleteWorktree,
    /// No row matched: the event does not apply in this state, or its guard failed.
    Rejected,
}

/// The output of one step: the next operation and the action that the driver takes.
pub struct StepResult {
    pub op: Op,
    pub action: Action,
}

/// Where a block routes, from the block count before the step (Q1).
/// The second block goes to a human ("If the same operation is blocked a second time, the driver asks a human
/// directly"), but Q1 ranks above the method: the driver adds the question to the next questionnaire, marked as a
/// second block, and the orchestrator sends it.
/// OPEN: the source names only the first and the second block. A third or later block routes like the second one
/// (to the next questionnaire), because that is the simplest reading. Source: row "Running | Need-info event"
/// ("to the orchestrator on the first block of this operation, to a human on the second"), the last sentence of
/// "Escalate after a fixed budget", and decision Q1.
pub open spec fn route_for(blocks_before: u8) -> RouteTarget {
    if blocks_before == 0 {
        RouteTarget::Orchestrator
    } else {
        RouteTarget::NextQuestionnaireSecondBlock
    }
}

/// The operation after it enters Blocked: the block count goes up by one.
/// OPEN: the source does not bound the count. It saturates at 255 so that it stays a u8; every value from 1 up
/// routes the same way, so saturation changes no routing.
pub open spec fn enter_blocked(op: Op) -> Op {
    Op {
        state: OpState::Blocked,
        retries_left: op.retries_left,
        blocks: if op.blocks < 255 { (op.blocks + 1) as u8 } else { 255u8 },
    }
}

/// The operation with a new state and both counters kept.
pub open spec fn with_state(op: Op, s: OpState) -> Op {
    Op { state: s, retries_left: op.retries_left, blocks: op.blocks }
}

/// The result when no row matches.
/// Closed-world reading (mine, the table does not state it): an event that does not apply in the current state, or
/// whose guard fails, leaves the operation as it is, and the action says that the event was rejected.
pub open spec fn rejected(op: Op) -> StepResult {
    StepResult { op: op, action: Action::Rejected }
}

/// One step of the operation state machine: a direct transcription of the table, one arm per row, in table order.
pub open spec fn spec_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        // Row 1: Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set
        (OpState::Planned, Event::PredecessorFinished) => if f.all_predecessors_done {
            StepResult { op: with_state(op, OpState::Ready), action: Action::AddToReadySet }
        } else {
            rejected(op)
        },
        // Row 2: Ready | The schedule assigns a slot | The position has free capacity | Running | Create the
        // worktree, start a session with the brief
        (OpState::Ready, Event::SlotAssigned) => if f.free_capacity {
            StepResult { op: with_state(op, OpState::Running), action: Action::CreateWorktreeAndStartSession }
        } else {
            rejected(op)
        },
        // Row 3: Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer
        (OpState::Running, Event::ResultFileWritten) => if f.schema_valid {
            StepResult { op: with_state(op, OpState::Gating), action: Action::PushBranchStartCiAndReviewer }
        } else {
            rejected(op)
        },
        // Row 4: Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first
        // block of this operation, to a human on the second
        (OpState::Running, Event::NeedInfo) => StepResult {
            op: enter_blocked(op),
            action: Action::RouteEvent { target: route_for(op.blocks) },
        },
        // Row 5: Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for
        // inspection, and route the event as above
        (OpState::Running, Event::TimeoutOrBudgetSpent) => StepResult {
            op: enter_blocked(op),
            action: Action::StopSessionKeepWorktreeAndRoute { target: route_for(op.blocks) },
        },
        // Row 6: Gating | All gates pass | Every review finding has a disposition | Done | Merge, release
        // successors, re-solve
        (OpState::Gating, Event::AllGatesPass) => if f.every_finding_disposed {
            StepResult { op: with_state(op, OpState::Done), action: Action::MergeReleaseSuccessorsResolve }
        } else {
            rejected(op)
        },
        // Row 7: Gating | A gate fails | Retries left | Ready | Attach the failure log to the next brief, with
        // holdouts as a count only
        // Row 8: Gating | A gate fails | No retries left | Blocked | Route the event: to the orchestrator on the
        // first block of this operation, to a human on the second (with Q17: the driver then asks for a split)
        // Row 7 lowers the count by one: "Each retry starts a fresh session with the failure log" against a number
        // of retries that pdd.toml sets (paragraph "Escalate after a fixed budget").
        // OPEN: Q17 ("the driver then asks for a split") is read as part of the action of row 8, the only row where
        // the retry budget is spent. The method gives the orchestrator three choices there ("split the unit, change
        // the plan, or ask a human"); the action here only asks for a split and leaves the choice to whoever gets
        // the route. The excerpt of Q17 does not name the row it answers, so this is a finding for the owner.
        // Source: decision Q17 and "When the budget is spent, the operation goes to Blocked and the orchestrator
        // decides".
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
        // Row 9: Blocked | Answer or repair applied | Repair valid | Ready | Re-solve
        // OPEN: the source does not say whether an applied answer or repair resets the retry count or the block
        // count. The simplest reading keeps both: a repair that wants more retries must say so outside this
        // machine. Source: row 9 and "Escalate after a fixed budget", which says neither.
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid {
            StepResult { op: with_state(op, OpState::Ready), action: Action::Resolve }
        } else {
            rejected(op)
        },
        // Row 10: Done | An upstream statement reopens | None | Planned | Mark the work for redo
        // OPEN: the source does not say whether the redo starts with a fresh retry budget or block count. The
        // simplest reading keeps both. Source: row 10.
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult {
            op: with_state(op, OpState::Planned),
            action: Action::MarkWorkForRedo,
        },
        // Row 11: Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree
        // OPEN: "Any state" is read as every state except Cancelled itself, because the sentence under the diagram
        // says an operation "can also end in Cancelled": Cancelled is final, so a second cancel is rejected.
        // Source: row 11 and that sentence.
        (_, Event::RepairRemovesNode) => if op.state is Cancelled {
            rejected(op)
        } else {
            StepResult { op: with_state(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree }
        },
        // Closed world: every other pair of state and event is rejected.
        _ => rejected(op),
    }
}

/// Facts with every guard true.
pub open spec fn all_true() -> Facts {
    Facts {
        all_predecessors_done: true,
        free_capacity: true,
        schema_valid: true,
        every_finding_disposed: true,
        repair_valid: true,
    }
}

// Golden cases. Each one is a concrete input and the expected output from the table.

// Row 1: Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set
proof fn golden_01() {
    let r = spec_step(Op { state: OpState::Planned, retries_left: 2, blocks: 0 }, Event::PredecessorFinished, all_true());
    assert(r.op == Op { state: OpState::Ready, retries_left: 2, blocks: 0 });
    assert(r.action == Action::AddToReadySet);
}

// Row 2: Ready | The schedule assigns a slot | The position has free capacity | Running | Create the worktree,
// start a session with the brief
proof fn golden_02() {
    let r = spec_step(Op { state: OpState::Ready, retries_left: 2, blocks: 0 }, Event::SlotAssigned, all_true());
    assert(r.op == Op { state: OpState::Running, retries_left: 2, blocks: 0 });
    assert(r.action == Action::CreateWorktreeAndStartSession);
}

// Row 3: Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer
proof fn golden_03() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::ResultFileWritten, all_true());
    assert(r.op == Op { state: OpState::Gating, retries_left: 2, blocks: 0 });
    assert(r.action == Action::PushBranchStartCiAndReviewer);
}

// Row 4: Running | Need-info event | None | Blocked | Route the event: to the orchestrator on the first block of
// this operation, to a human on the second (here: the first block)
proof fn golden_04() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::NeedInfo, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 2, blocks: 1 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::Orchestrator });
}

// Row 5: Running | Timeout or budget spent | None | Blocked | Stop the session, keep the worktree for inspection,
// and route the event as above (here: the second block, so Q1 applies)
proof fn golden_05() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 2, blocks: 1 }, Event::TimeoutOrBudgetSpent, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 2, blocks: 2 });
    assert(r.action == Action::StopSessionKeepWorktreeAndRoute { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Row 6: Gating | All gates pass | Every review finding has a disposition | Done | Merge, release successors,
// re-solve
proof fn golden_06() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::AllGatesPass, all_true());
    assert(r.op == Op { state: OpState::Done, retries_left: 2, blocks: 0 });
    assert(r.action == Action::MergeReleaseSuccessorsResolve);
}

// Row 7: Gating | A gate fails | Retries left | Ready | Attach the failure log to the next brief, with holdouts as
// a count only
proof fn golden_07() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::GateFails, all_true());
    assert(r.op == Op { state: OpState::Ready, retries_left: 1, blocks: 0 });
    assert(r.action == Action::AttachFailureLogToNextBrief);
}

// Row 8: Gating | A gate fails | No retries left | Blocked | Route the event: to the orchestrator on the first
// block of this operation, to a human on the second (with Q17: ask for a split)
proof fn golden_08() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 0, blocks: 0 }, Event::GateFails, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 0, blocks: 1 });
    assert(r.action == Action::RouteEventAndAskForSplit { target: RouteTarget::Orchestrator });
}

// Row 9: Blocked | Answer or repair applied | Repair valid | Ready | Re-solve
proof fn golden_09() {
    let r = spec_step(Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, all_true());
    assert(r.op == Op { state: OpState::Ready, retries_left: 0, blocks: 1 });
    assert(r.action == Action::Resolve);
}

// Row 10: Done | An upstream statement reopens | None | Planned | Mark the work for redo
proof fn golden_10() {
    let r = spec_step(Op { state: OpState::Done, retries_left: 1, blocks: 1 }, Event::UpstreamStatementReopens, all_true());
    assert(r.op == Op { state: OpState::Planned, retries_left: 1, blocks: 1 });
    assert(r.action == Action::MarkWorkForRedo);
}

// Row 11: Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree
// (here from Gating, with every guard fact false, because the row has no guard)
proof fn golden_11() {
    let f = Facts {
        all_predecessors_done: false,
        free_capacity: false,
        schema_valid: false,
        every_finding_disposed: false,
        repair_valid: false,
    };
    let r = spec_step(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::RepairRemovesNode, f);
    assert(r.op == Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 });
    assert(r.action == Action::StopSessionDeleteWorktree);
}

// Closed world (mine): row 1 with its guard false. The operation stays as it is and the event is rejected.
proof fn golden_12() {
    let f = Facts {
        all_predecessors_done: false,
        free_capacity: true,
        schema_valid: true,
        every_finding_disposed: true,
        repair_valid: true,
    };
    let op = Op { state: OpState::Planned, retries_left: 2, blocks: 0 };
    let r = spec_step(op, Event::PredecessorFinished, f);
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Closed world (mine): an event that no row lists for the state. Done does not take "A gate fails".
proof fn golden_13() {
    let op = Op { state: OpState::Done, retries_left: 2, blocks: 0 };
    let r = spec_step(op, Event::GateFails, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Closed world (mine) with the OPEN reading of row 11: Cancelled is final, so a second cancel is rejected.
proof fn golden_14() {
    let op = Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 };
    let r = spec_step(op, Event::RepairRemovesNode, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

} // verus!
