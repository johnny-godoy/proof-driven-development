// pdd-mutant: machine/late_need_info_on_gating_blocks
// pdd-input: (Op { state: OpState::Gating, retries_left: 2, blocks: 0 }, Event::NeedInfo, all_true())
// pdd-idea: A late need-info event on a Gating operation blocks it as an error.
// pdd-why-wrong: source/decision-0004.md, table "The machine after this decision": "Any other event that no row lists for Ready, Running, Gating or Blocked, except \"an upstream statement reopens\" | Error | Ignored"
pub open spec fn mutant_step(op: Op, ev: Event, f: Facts) -> StepResult {
    match (op.state, ev) {
        (OpState::Gating, Event::NeedInfo) => error(op),
        _ => spec_step(op, ev, f),
    }
}
