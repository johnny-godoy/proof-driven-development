// pdd-mutant: machine/g80
// pdd-input: (Op { state: OpState::Cancelled, retries_left: 2, blocks: 0 }, Event::RepairRemovesNode, Facts { all_predecessors_done: true, free_capacity: true, schema_valid: true, every_finding_disposed: true, repair_valid: true })
// pdd-idea: is-variant: `op.state is Cancelled` is never true (spec.rs line 241)
// pdd-why-wrong: OPEN: row 11, a second cancel from Cancelled
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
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
        (_, Event::RepairRemovesNode) => if false {
            rejected(op)
        } else {
            StepResult { op: with_state(op, OpState::Cancelled), action: Action::StopSessionDeleteWorktree }
        },
        // Closed world: every other pair of state and event is rejected.
        _ => rejected(op),
    }
}
