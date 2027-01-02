// pdd-mutant: facts/a_small_finding_cannot_be_postponed
// pdd-input: (Standing::Noted, FindingEvent::OwnerPostpones)
// pdd-idea: A small finding keeps its place, so the wish of the owner is lost.
// pdd-why-wrong: "Until you merge, you can turn it into a task with a date." (proposal 0026)
pub open spec fn mutant_standing_after(standing: Standing, event: FindingEvent) -> Standing {
    match event {
        FindingEvent::OwnerPostpones => if standing == Standing::Noted { Standing::Noted } else { Standing::Postponed },
        _ => spec_standing_after(standing, event),
    }
}
