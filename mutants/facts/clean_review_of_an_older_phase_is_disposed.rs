// pdd-mutant: facts/clean_review_of_an_older_phase_is_disposed
// pdd-input: (ReviewEnd::ValidResult { phase: 2, findings: seq![] }, 3)
// pdd-idea: A valid review with no findings counts also when it is about an earlier phase than the live one.
// pdd-why-wrong: "'Every finding has a disposition' is true exactly when the reviewer of the live phase gave a valid result with no findings"
pub open spec fn mutant_every_finding_disposed(end: ReviewEnd, live_phase: u32) -> bool {
    match end {
        ReviewEnd::ValidResult { phase, findings } => phase <= live_phase && findings.len() == 0,
        _ => spec_every_finding_disposed(end, live_phase),
    }
}
