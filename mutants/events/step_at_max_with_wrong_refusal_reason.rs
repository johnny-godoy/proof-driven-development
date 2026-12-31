// pdd-mutant: events/step_at_max_with_wrong_refusal_reason
// pdd-input: (Filter { phase: u32::MAX }, op_in(OpState::Gating, 1, 0), Tag { phase: u32::MAX }, Event::GateFails, all_true())
// pdd-idea: A step that acts at u32::MAX is refused with the reason PhaseNeverGiven instead of NoNextPhaseNumber.
// pdd-why-wrong: "An event from an older session or CI run never reaches `step`" (F6: the refusal is that no number can be given twice)
pub open spec fn mutant_filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> FilteredStep {
    match spec_filtered_step(filter, op, tag, ev, f) {
        FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber } => FilteredStep::Refused { reason: Refusal::PhaseNeverGiven },
        o => o,
    }
}
