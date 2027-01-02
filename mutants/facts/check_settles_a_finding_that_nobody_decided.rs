// pdd-mutant: facts/check_settles_a_finding_that_nobody_decided
// pdd-input: (Standing::Open, FindingEvent::CheckSaysFixed)
// pdd-idea: A session can settle a serious finding alone.
// pdd-why-wrong: "A serious finding has no decision: No" (proposal 0026)
pub open spec fn mutant_standing_after(standing: Standing, event: FindingEvent) -> Standing {
    match event {
        FindingEvent::CheckSaysFixed => if standing == Standing::Open { Standing::Fixed } else { spec_standing_after(standing, event) },
        _ => spec_standing_after(standing, event),
    }
}
