// pdd-mutant: facts/not_fixed_opens_a_postponed_finding_again
// pdd-input: (Standing::Postponed, FindingEvent::CheckSaysNotFixed)
// pdd-idea: Not fixed means open, whatever the owner decided.
// pdd-why-wrong: "you postponed or rejected that finding": "Yes" (proposal 0026)
pub open spec fn mutant_standing_after(standing: Standing, event: FindingEvent) -> Standing {
    match event {
        FindingEvent::CheckSaysNotFixed => Standing::Open,
        _ => spec_standing_after(standing, event),
    }
}
