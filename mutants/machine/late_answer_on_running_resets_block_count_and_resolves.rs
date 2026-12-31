// pdd-mutant: machine/late_answer_on_running_resets_block_count_and_resolves
// pdd-input: (Op { state: OpState::Running, retries_left: 2, blocks: 1 }, Event::AnswerOrRepairApplied, all_true())
// pdd-idea: A late valid answer on a Running operation keeps it Running but sets the block count to 0 and re-solves.
// pdd-why-wrong: source/decision-0004.md, table: "Any other event that no row lists for Ready, Running, Gating or Blocked, except \"an upstream statement reopens\" | Error | Ignored"; "Ignored": "the driver takes no action"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Running, Event::AnswerOrRepairApplied) => StepResult { op: with_state_reset_blocks(op, OpState::Running), action: Action::Resolve },
        _ => spec_step(op, ev, f),
    }
}
