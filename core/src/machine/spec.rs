// Spec of the operation state machine of pdd.
//
// Source: docs/method.md at 7836f0ca3d4d955d48b8042a19309c182eb93c96, lines 538-565 (the state table, the
// sentence under the diagram and the paragraph "Escalate after a fixed budget"), with the owner's answers Q1 and Q17 of decisions/0002-second-questionnaire.md applied
// where they rank above the method. Q2 (Done merges at once) agrees with the table's "Merge" action and changes
// nothing here. Q14 (the owner decides an ambiguous source) does not touch this machine.
//
// Decision 0003 (decisions/0003, answers to questionnaire 0003, with clarifications C1 to C3) ranks above decision
// 0002 and the method, and is applied here: Q1 (a failed guard is an error that blocks the operation, routed like
// need-info), C1 (row 1 is exempt), C2 (Done ignores stray events), Q2 (Cancelled is final), Q3 and Q5 (a valid
// repair resets the block count and keeps the retry count), Q6 and C3 (a redo does the same), Q4 (a third or later
// block routes like the second) and Q7 (row 8 routes and asks for a split).
// Q3 and Q6 go against the method's sentence "If the same operation is blocked a second time, the driver asks a
// human directly": after a repair or a redo, the next block goes to the orchestrator again. The owner chose this.
//
// Decision 0004 (answers to questionnaire 0004, with two clarifications) ranks above decision 0003, decision 0002
// and the method, and is applied here:
// - "Planned operations ignore unexpected events": on Planned, every event other than "A predecessor finishes" and
//   "A repair removes the node" is ignored (Rejected).
// - "A blocked operation ignores its session's timeout": "Timeout or budget spent" on Blocked is ignored.
// - "Late or repeated events are ignored", with the clarification "The test for a late or repeated event": on Ready,
//   Running, Gating and Blocked, an event that no row lists for the state is ignored when a row could have applied
//   it earlier in the same attempt and the operation could have moved from there to its state now
//   (`explained_by_earlier_step`). Otherwise it is an error, as decision 0003 Q1 says.
// - The clarification "What still stops an operation": only a failed check (rows 2, 3, 6 and 9) and "An upstream
//   statement reopens" on Ready, Running, Gating or Blocked stay errors. `lemma_late_event_test_on_active_states`
//   checks that the test gives exactly this list.
// - "The count of stops ends at 255": the block count stays at 255 (`enter_blocked`).
// - "Fix the source cited by the first rule" and "Approve the other nine rules as final" change statements, not this
//   machine.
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
    /// first block of this operation". Decision 0003 Q3 and Q6: a valid answer or repair (row 9) and a redo
    /// (row 10) set it back to 0, so it counts the blocks since the last repair or redo. Decision 0004, "The count
    /// of stops ends at 255": it stays at 255.
    pub blocks: u8,
}

/// Where the driver routes a blocking event.
pub enum RouteTarget {
    /// "to the orchestrator on the first block of this operation"
    Orchestrator,
    /// "to a human on the second", as Q1 reads it: the driver adds the question to the next questionnaire, marked
    /// as a second block, and the orchestrator sends it, so only the orchestrator talks to humans. Decision 0003
    /// Q4: a third or later block routes here too.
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
    /// spent, so the driver also asks for a split. Decision 0003 Q7: the driver routes the event and names a split
    /// as the first option; the orchestrator may still change the plan or ask a human.
    RouteEventAndAskForSplit { target: RouteTarget },
    /// "Re-solve"
    Resolve,
    /// "Mark the work for redo"
    MarkWorkForRedo,
    /// "Stop the session, delete the worktree"
    StopSessionDeleteWorktree,
    /// The operation stays exactly as it is and the driver takes no action ("Ignored" in decision 0004). Used only
    /// where a decision says nothing happens: row 1 with its guard false (decision 0003 C1), an event other than
    /// rows 10 and 11 on Done (C2), any event on Cancelled (Q2), an event other than rows 1 and 11 on Planned
    /// (decision 0004, "Planned operations ignore unexpected events"), and a late or repeated event on Ready,
    /// Running, Gating or Blocked (decision 0004, "Late or repeated events are ignored" and "A blocked operation
    /// ignores its session's timeout").
    Rejected,
}

/// The output of one step: the next operation and the action that the driver takes.
pub struct StepResult {
    pub op: Op,
    pub action: Action,
}

/// Where a block routes, from the block count before the step (decision 0002 Q1).
/// The second block goes to a human ("If the same operation is blocked a second time, the driver asks a human
/// directly"), but decision 0002 Q1 ranks above the method: the driver adds the question to the next questionnaire,
/// marked as a second block, and the orchestrator sends it.
/// Decision 0003 Q4: a third or later block routes like the second one, to a human through the next questionnaire.
/// Decision 0003 Q3 and Q6 reset the count on a repair or a redo, so "first" means the first block since then.
pub open spec fn route_for(blocks_before: u8) -> RouteTarget {
    if blocks_before == 0 {
        RouteTarget::Orchestrator
    } else {
        RouteTarget::NextQuestionnaireSecondBlock
    }
}

/// The operation after it enters Blocked: the block count goes up by one.
/// Decision 0004, "The count of stops ends at 255": the count stays at 255, so that it stays a u8. Every count from
/// 1 up routes the same way (`route_for`), so the limit changes nothing else.
pub open spec fn enter_blocked(op: Op) -> Op {
    Op {
        state: OpState::Blocked,
        retries_left: op.retries_left,
        blocks: if op.blocks < 255 { (op.blocks + 1) as u8 } else { 255u8 },
    }
}

/// The operation after a valid answer or repair (row 9, decision 0003 Q3 and Q5) or a redo (row 10, decision 0003
/// Q6 and C3): the new state, the block count set to zero, the retry count kept.
pub open spec fn with_state_reset_blocks(op: Op, s: OpState) -> Op {
    Op { state: s, retries_left: op.retries_left, blocks: 0 }
}

/// The operation with a new state and both counters kept.
pub open spec fn with_state(op: Op, s: OpState) -> Op {
    Op { state: s, retries_left: op.retries_left, blocks: op.blocks }
}

/// The result where a decision says nothing happens: the operation stays exactly as it is and the driver takes no
/// action. Cases: row 1 with its guard false (decision 0003 C1), a stray event on Done (C2), any event on Cancelled
/// (Q2), an unexpected event on Planned (decision 0004, "Planned operations ignore unexpected events"), and a late
/// or repeated event (decision 0004, "Late or repeated events are ignored").
pub open spec fn rejected(op: Op) -> StepResult {
    StepResult { op: op, action: Action::Rejected }
}

/// The result of an error. Decision 0004, clarification "What still stops an operation": only a failed check (rows
/// 2, 3, 6, 9) and "An upstream statement reopens" on Ready, Running, Gating or Blocked. Decision 0003 Q1, kept by
/// decision 0004 ("The same"): "the operation goes to Blocked and the event is routed like a need-info event", so
/// the next operation and the action are those of row 4: enter Blocked, route by the block count before the step.
pub open spec fn error(op: Op) -> StepResult {
    StepResult { op: enter_blocked(op), action: Action::RouteEvent { target: route_for(op.blocks) } }
}

/// The states where a row of the table applies the event: the "From" cell of each row with that event, whatever
/// its guard. Row 11 ("Any state") applies on every state except Cancelled (decision 0003 Q2).
pub open spec fn row_applies_on(s: OpState, ev: Event) -> bool {
    match ev {
        Event::PredecessorFinished => s is Planned,
        Event::SlotAssigned => s is Ready,
        Event::ResultFileWritten => s is Running,
        Event::NeedInfo => s is Running,
        Event::TimeoutOrBudgetSpent => s is Running,
        Event::AllGatesPass => s is Gating,
        Event::GateFails => s is Gating,
        Event::AnswerOrRepairApplied => s is Blocked,
        Event::UpstreamStatementReopens => s is Done,
        Event::RepairRemovesNode => !(s is Cancelled),
    }
}

/// Whether an operation in state `from` can reach state `to` in zero or more steps of the same attempt. Decision
/// 0004, clarification "The test for a late or repeated event": an attempt ends at a redo (row 10, Done to
/// Planned), so that step is not counted. The other steps of `spec_step` are: Planned to Ready (row 1); Ready to
/// Running (row 2); Running to Gating (row 3); Running to Blocked (rows 4, 5); Gating to Done, Ready or Blocked
/// (rows 6, 7, 8); Blocked to Ready (row 9); any state but Cancelled to Cancelled (row 11); and an error, which goes
/// to Blocked. `lemma_reachable_in_attempt_is_closed` checks that this relation contains every such step.
/// The relation is read off those steps by hand: Planned reaches every state; Ready, Running, Gating and Blocked reach
/// every state except Planned; Done reaches only Done and Cancelled; Cancelled reaches only itself. The lemma proves
/// only that it is large enough; that it is not too large rests on this reading, and the two lemmas on the test pin
/// what the test decides on every state.
pub open spec fn reachable_in_attempt(from: OpState, to: OpState) -> bool {
    match from {
        OpState::Planned => true,
        OpState::Ready => !(to is Planned),
        OpState::Running => !(to is Planned),
        OpState::Gating => !(to is Planned),
        OpState::Blocked => !(to is Planned),
        OpState::Done => to is Done || to is Cancelled,
        OpState::Cancelled => to is Cancelled,
    }
}

/// Decision 0004, clarification "The test for a late or repeated event": "An event is ignored when a rule could
/// have applied it earlier in the same attempt, and the operation could have moved from that state to where it is
/// now." True when some state `e` has a row that applies `ev` and `e` reaches `s` in the same attempt.
pub open spec fn explained_by_earlier_step(s: OpState, ev: Event) -> bool {
    (row_applies_on(OpState::Planned, ev) && reachable_in_attempt(OpState::Planned, s))
    || (row_applies_on(OpState::Ready, ev) && reachable_in_attempt(OpState::Ready, s))
    || (row_applies_on(OpState::Running, ev) && reachable_in_attempt(OpState::Running, s))
    || (row_applies_on(OpState::Gating, ev) && reachable_in_attempt(OpState::Gating, s))
    || (row_applies_on(OpState::Blocked, ev) && reachable_in_attempt(OpState::Blocked, s))
    || (row_applies_on(OpState::Done, ev) && reachable_in_attempt(OpState::Done, s))
    || (row_applies_on(OpState::Cancelled, ev) && reachable_in_attempt(OpState::Cancelled, s))
}

/// One step of the operation state machine: a direct transcription of the table, one arm per row, in table order.
pub open spec fn spec_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        // Row 1: Planned | A predecessor finishes | All predecessors Done | Ready | Add it to the solver's ready set
        // Decision 0003 C1: with the guard false the operation stays Planned and the driver does nothing; this is
        // the normal case for an operation with several predecessors, not an error.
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
            // Decision 0004, "What still stops an operation": a failed check (no free capacity) is an error.
            error(op)
        },
        // Row 3: Running | Result file written | Schema valid | Gating | Push the branch, start CI and the reviewer
        (OpState::Running, Event::ResultFileWritten) => if f.schema_valid {
            StepResult { op: with_state(op, OpState::Gating), action: Action::PushBranchStartCiAndReviewer }
        } else {
            // Decision 0004, "What still stops an operation": a failed check (an invalid result) is an error.
            error(op)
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
            // Decision 0004, "What still stops an operation": a failed check (an undisposed review finding) is an
            // error.
            error(op)
        },
        // Row 7: Gating | A gate fails | Retries left | Ready | Attach the failure log to the next brief, with
        // holdouts as a count only
        // Row 8: Gating | A gate fails | No retries left | Blocked | Route the event: to the orchestrator on the
        // first block of this operation, to a human on the second (with Q17: the driver then asks for a split)
        // Row 7 lowers the count by one: "Each retry starts a fresh session with the failure log" against a number
        // of retries that pdd.toml sets (paragraph "Escalate after a fixed budget").
        // Decision 0003 Q7 confirms that decision 0002 Q17 ("the driver then asks for a split") is part of the
        // action of row 8: the driver routes the event and names a split as the first option; the orchestrator may
        // still change the plan or ask a human. The guards "Retries left" and "No retries left" cover every case,
        // so rows 7 and 8 have no failed guard.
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
        // Decision 0003 Q3: an applied answer or repair sets the block count to zero, so the next block goes to the
        // orchestrator again. Q5: the retry count is kept; a repair that wants more retries must change the plan.
        (OpState::Blocked, Event::AnswerOrRepairApplied) => if f.repair_valid {
            StepResult { op: with_state_reset_blocks(op, OpState::Ready), action: Action::Resolve }
        } else {
            // Decision 0004, "What still stops an operation": a failed check (an invalid repair) is an error: the
            // operation stays Blocked with the block count up by one, and the event is routed.
            error(op)
        },
        // Row 10: Done | An upstream statement reopens | None | Planned | Mark the work for redo
        // Decision 0003 Q6 and C3: on a redo only the block count goes to zero; the retry count is kept.
        (OpState::Done, Event::UpstreamStatementReopens) => StepResult {
            op: with_state_reset_blocks(op, OpState::Planned),
            action: Action::MarkWorkForRedo,
        },
        // Row 11: Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree
        // Decision 0003 Q2: Cancelled is final, so "Any state" is every state except Cancelled; a second removal is
        // rejected, with no action.
        (_, Event::RepairRemovesNode) => if op.state is Cancelled {
            rejected(op)
        } else {
            StepResult { op: with_state(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree }
        },
        // Decision 0003 C2: Done is already merged; any event other than rows 10 and 11 leaves it Done, with no
        // action.
        (OpState::Done, _) => rejected(op),
        // Decision 0003 Q2: Cancelled is final; no event leaves it.
        (OpState::Cancelled, _) => rejected(op),
        // Decision 0004, "Planned operations ignore unexpected events": the event is ignored, as on a finished
        // operation. Only "all predecessors finished" (row 1) makes it ready.
        (OpState::Planned, _) => rejected(op),
        // Ready, Running, Gating or Blocked with an event that no row lists for the state.
        // Decision 0004, "Late or repeated events are ignored" and "A blocked operation ignores its session's
        // timeout", with the clarification "The test for a late or repeated event": the event is ignored when an
        // earlier step of the same attempt explains it. Otherwise it is an error; by the clarification "What still
        // stops an operation" and `lemma_late_event_test_on_active_states`, that is only "An upstream statement
        // reopens", which goes to Blocked and is routed (decision 0004 keeps the decision 0003 Q1 action: "The
        // same").
        _ => if explained_by_earlier_step(op.state, ev) {
            rejected(op)
        } else {
            error(op)
        },
    }
}

/// Every state reaches itself in the same attempt (zero steps).
proof fn lemma_reachable_in_attempt_is_reflexive(s: OpState)
    ensures
        reachable_in_attempt(s, s),
{
}

/// `reachable_in_attempt` contains every step of `spec_step` except the redo (row 10), which ends the attempt: if
/// `a` reaches the state of `op`, it also reaches the state after any step from `op` that is not a redo.
proof fn lemma_reachable_in_attempt_is_closed(a: OpState, op: Op, ev: Event, f: Facts)
    requires
        reachable_in_attempt(a, op.state),
        !(op.state is Done && ev is UpstreamStatementReopens),
    ensures
        reachable_in_attempt(a, spec_step(op, ev, f).op.state),
{
}

/// The pair-by-pair check of the test on Ready, Running, Gating and Blocked: an earlier step of the same attempt
/// explains every event except "An upstream statement reopens". This agrees with the clarification "What still
/// stops an operation" item 2: "Only Done applies this event, and an attempt never leaves Done".
proof fn lemma_late_event_test_on_active_states(s: OpState, ev: Event)
    requires
        s is Ready || s is Running || s is Gating || s is Blocked,
    ensures
        explained_by_earlier_step(s, ev) <==> !(ev is UpstreamStatementReopens),
{
}

/// On Planned the test alone explains only rows 1 and 11: Planned starts an attempt, so no earlier step of the same
/// attempt exists. Decision 0004, "Planned operations ignore unexpected events", decides the other events on
/// Planned (ignored), and the clarification "What still stops an operation" does not list Planned, so the two agree.
proof fn lemma_late_event_test_on_planned(ev: Event)
    ensures
        explained_by_earlier_step(OpState::Planned, ev) <==> (ev is PredecessorFinished || ev is RepairRemovesNode),
{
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

/// Facts with every guard false.
pub open spec fn all_false() -> Facts {
    Facts {
        all_predecessors_done: false,
        free_capacity: false,
        schema_valid: false,
        every_finding_disposed: false,
        repair_valid: false,
    }
}

// Golden cases. Each one is a concrete input and the expected output from the table, with decisions 0003 and 0004
// applied. golden_01 to golden_11: one per table row. golden_12 to golden_21 and golden_26 to golden_33: the table
// "The machine after this decision" of decision 0004. golden_22 to golden_25: cases of decision 0003 that decision
// 0004 keeps.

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
// and route the event as above (here: the second block, so decision 0002 Q1 applies)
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

// Row 8: Gating | A gate fails | No retries left | Blocked | Route the event (with decision 0002 Q17 and decision
// 0003 Q7: route and ask for a split). This is also the case "Row 8 action" of decision 0003.
proof fn golden_08() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 0, blocks: 0 }, Event::GateFails, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 0, blocks: 1 });
    assert(r.action == Action::RouteEventAndAskForSplit { target: RouteTarget::Orchestrator });
}

// Row 9: Blocked | Answer or repair applied | Repair valid | Ready | Re-solve. Decision 0003 case "Row 9, a valid
// repair": block count to zero, retry count kept (Q3, Q5).
proof fn golden_09() {
    let r = spec_step(Op { state: OpState::Blocked, retries_left: 1, blocks: 2 }, Event::AnswerOrRepairApplied, all_true());
    assert(r.op == Op { state: OpState::Ready, retries_left: 1, blocks: 0 });
    assert(r.action == Action::Resolve);
}

// Row 10: Done | An upstream statement reopens | None | Planned | Mark the work for redo. Decision 0003 case "Row 10,
// a redo": block count to zero, retry count kept (Q6, C3).
proof fn golden_10() {
    let r = spec_step(Op { state: OpState::Done, retries_left: 1, blocks: 1 }, Event::UpstreamStatementReopens, all_true());
    assert(r.op == Op { state: OpState::Planned, retries_left: 1, blocks: 0 });
    assert(r.action == Action::MarkWorkForRedo);
}

// Row 11: Any state | A repair removes the node | None | Cancelled | Stop the session, delete the worktree
// (here from Gating, with every guard fact false, because the row has no guard)
proof fn golden_11() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::RepairRemovesNode, all_false());
    assert(r.op == Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 });
    assert(r.action == Action::StopSessionDeleteWorktree);
}

// Decision 0004 case "A failed check (rows 2, 3, 6 and 9)", row 2 (no free capacity): Blocked, block count up by
// one, routed like need-info.
proof fn golden_12() {
    let r = spec_step(Op { state: OpState::Ready, retries_left: 2, blocks: 0 }, Event::SlotAssigned, all_false());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 2, blocks: 1 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::Orchestrator });
}

// Decision 0004 case "A failed check", row 3 (an invalid result), here on the second block, so it routes to the next
// questionnaire.
proof fn golden_13() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 2, blocks: 1 }, Event::ResultFileWritten, all_false());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 2, blocks: 2 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Decision 0004 case "A failed check", row 6 (an undisposed review finding).
proof fn golden_14() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 1, blocks: 0 }, Event::AllGatesPass, all_false());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 1, blocks: 1 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::Orchestrator });
}

// Decision 0004 case "A failed check", row 9 (an invalid repair): the operation stays Blocked, the block count goes
// up by one, and the event is routed.
proof fn golden_15() {
    let r = spec_step(Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::AnswerOrRepairApplied, all_false());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 0, blocks: 2 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Decision 0004 case "An event other than 'a predecessor finishes' or 'a repair removes the node' on Planned":
// "The schedule assigns a slot" is ignored ("Planned operations ignore unexpected events").
proof fn golden_16() {
    let op = Op { state: OpState::Planned, retries_left: 2, blocks: 0 };
    let r = spec_step(op, Event::SlotAssigned, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "Any other event that no row lists for Ready, Running, Gating or Blocked": a repeated
// "Need-info event" on Blocked is ignored (row 4 applied the first copy on Running, and Running leads to Blocked).
proof fn golden_17() {
    let op = Op { state: OpState::Blocked, retries_left: 2, blocks: 1 };
    let r = spec_step(op, Event::NeedInfo, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "Done, Cancelled, and row 1 with its check false": row 1 with its check false, the operation
// stays as it is and the driver does nothing (decision 0003 C1).
proof fn golden_18() {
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

// Decision 0004 case "Done, Cancelled, and row 1 with its check false": a late "A gate fails" leaves Done as it is,
// with no action (decision 0003 C2).
proof fn golden_19() {
    let op = Op { state: OpState::Done, retries_left: 2, blocks: 0 };
    let r = spec_step(op, Event::GateFails, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "Done, Cancelled, and row 1 with its check false": a second removal on Cancelled is rejected,
// with no action (decision 0003 Q2).
proof fn golden_20() {
    let op = Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 };
    let r = spec_step(op, Event::RepairRemovesNode, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "Done, Cancelled, and row 1 with its check false": another event on Cancelled, here "An
// upstream statement reopens" (decision 0003 Q2).
proof fn golden_21() {
    let op = Op { state: OpState::Cancelled, retries_left: 1, blocks: 1 };
    let r = spec_step(op, Event::UpstreamStatementReopens, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0003 case "A third or later block": routed to the next questionnaire, like the second (Q4).
proof fn golden_22() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 2, blocks: 2 }, Event::NeedInfo, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 2, blocks: 3 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Decision 0003 case "Row 9, a valid repair", over three steps: after a repair of a twice-blocked operation, the next
// block goes to the orchestrator again (Q3).
proof fn golden_23() {
    let r1 = spec_step(Op { state: OpState::Blocked, retries_left: 0, blocks: 2 }, Event::AnswerOrRepairApplied, all_true());
    let r2 = spec_step(r1.op, Event::SlotAssigned, all_true());
    let r3 = spec_step(r2.op, Event::NeedInfo, all_true());
    assert(r3.op == Op { state: OpState::Blocked, retries_left: 0, blocks: 1 });
    assert(r3.action == Action::RouteEvent { target: RouteTarget::Orchestrator });
}

// Decision 0003 case "Row 10, a redo", with no retries left: the retry count stays 0 (C3).
proof fn golden_24() {
    let r = spec_step(Op { state: OpState::Done, retries_left: 0, blocks: 3 }, Event::UpstreamStatementReopens, all_false());
    assert(r.op == Op { state: OpState::Planned, retries_left: 0, blocks: 0 });
    assert(r.action == Action::MarkWorkForRedo);
}

// Decision 0003 case "Row 8 action", on a later block: route to the next questionnaire and ask for a split (Q4, Q7).
proof fn golden_25() {
    let r = spec_step(Op { state: OpState::Gating, retries_left: 0, blocks: 1 }, Event::GateFails, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 0, blocks: 2 });
    assert(r.action == Action::RouteEventAndAskForSplit { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Decision 0004 case "A timeout on Blocked": ignored ("A blocked operation ignores its session's timeout").
proof fn golden_26() {
    let op = Op { state: OpState::Blocked, retries_left: 1, blocks: 1 };
    let r = spec_step(op, Event::TimeoutOrBudgetSpent, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "An upstream statement reopens on Ready, Running, Gating or Blocked": an error, as before. Here
// on Running at the first block: Blocked, block count up by one, routed to the orchestrator.
proof fn golden_27() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 2, blocks: 0 }, Event::UpstreamStatementReopens, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 2, blocks: 1 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::Orchestrator });
}

// Decision 0004 case "An upstream statement reopens on Ready, Running, Gating or Blocked", here on Blocked after one
// block: the operation stays Blocked, the block count goes up by one, and the event is routed like a second block.
proof fn golden_28() {
    let r = spec_step(Op { state: OpState::Blocked, retries_left: 0, blocks: 1 }, Event::UpstreamStatementReopens, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 0, blocks: 2 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Decision 0004 case "The block count at 255": the count stays at 255 ("The count of stops ends at 255").
proof fn golden_29() {
    let r = spec_step(Op { state: OpState::Running, retries_left: 1, blocks: 255 }, Event::NeedInfo, all_true());
    assert(r.op == Op { state: OpState::Blocked, retries_left: 1, blocks: 255 });
    assert(r.action == Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock });
}

// Decision 0004 case "Any other event that no row lists for Ready, Running, Gating or Blocked", the example of the
// clarification "The test for a late or repeated event": a second "A gate fails" from the same CI run arrives after
// the operation went back to Ready, and is ignored.
proof fn golden_30() {
    let r1 = spec_step(Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::GateFails, all_true());
    let r2 = spec_step(r1.op, Event::GateFails, all_true());
    assert(r2.op == Op { state: OpState::Ready, retries_left: 1, blocks: 0 });
    assert(r2.action == Action::Rejected);
}

// Decision 0004 case "Any other event that no row lists for Ready, Running, Gating or Blocked", the example of the
// clarification "What still stops an operation": "All gates pass" on Running is ignored, because Gating leads back
// to Running through Ready.
proof fn golden_31() {
    let op = Op { state: OpState::Running, retries_left: 1, blocks: 0 };
    let r = spec_step(op, Event::AllGatesPass, all_true());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "Any other event that no row lists for Ready, Running, Gating or Blocked": a late "Answer or
// repair applied" on Gating is ignored (row 9 applies it on Blocked, and Blocked leads to Gating).
proof fn golden_32() {
    let op = Op { state: OpState::Gating, retries_left: 1, blocks: 0 };
    let r = spec_step(op, Event::AnswerOrRepairApplied, all_false());
    assert(r.op == op);
    assert(r.action == Action::Rejected);
}

// Decision 0004 case "An event other than 'a predecessor finishes' or 'a repair removes the node' on Planned": a
// repeated "An upstream statement reopens" right after a redo is ignored ("Planned operations ignore unexpected
// events").
proof fn golden_33() {
    let r1 = spec_step(Op { state: OpState::Done, retries_left: 1, blocks: 0 }, Event::UpstreamStatementReopens, all_true());
    let r2 = spec_step(r1.op, Event::UpstreamStatementReopens, all_true());
    assert(r2.op == Op { state: OpState::Planned, retries_left: 1, blocks: 0 });
    assert(r2.action == Action::Rejected);
}

} // verus!
