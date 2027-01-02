// pdd-mutant: facts/a_fix_stays_fixed_for_good
// pdd-input: (Standing::Fixed, FindingEvent::CheckSaysNotFixed)
// pdd-idea: A later check cannot open a fixed finding again.
// pdd-why-wrong: "A "no" to the first [...] stops the task and asks you." (proposal 0026)
pub open spec fn mutant_standing_after(standing: Standing, event: FindingEvent) -> Standing {
    match event {
        FindingEvent::CheckSaysNotFixed => if standing == Standing::Fixed { Standing::Fixed } else { spec_standing_after(standing, event) },
        _ => spec_standing_after(standing, event),
    }
}
