// pdd-mutant: facts/review_with_only_finding_id_zero_is_disposed
// pdd-input: (ReviewEnd::ValidResult { findings: seq![0] },)
// pdd-idea: A finding with the id 0 is read as no finding, so a review with only that one leaves nothing open.
// pdd-why-wrong: "'Every finding has a disposition' is true exactly when the reviewer of the live phase gave a valid result with no findings"
pub open spec fn mutant_every_finding_disposed(end: ReviewEnd) -> bool {
    match end {
        ReviewEnd::ValidResult { findings } => findings.len() == 0 || (findings.len() == 1 && findings[0] == 0),
        _ => false,
    }
}
