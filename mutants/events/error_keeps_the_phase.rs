// pdd-mutant: events/error_keeps_the_phase
// pdd-input: (Filter { phase: 4 }, Action::RouteEvent { target: RouteTarget::NextQuestionnaireSecondBlock })
// pdd-idea: An error that routes the event (Blocked to Blocked on a failed guard) keeps the phase, so the old block's answer stays live.
// pdd-why-wrong: "drops an event from an older session or CI run before it reaches the state machine" (G1: Blocked to Blocked on a failed guard must open a new block)
pub open spec fn mutant_phase_after(filter: Filter, action: Action) -> Option<Filter> {
    if action is RouteEvent { Some(filter) } else { spec_phase_after(filter, action) }
}
