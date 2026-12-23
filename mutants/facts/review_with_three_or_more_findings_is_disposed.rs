// pdd-mutant: facts/review_with_three_or_more_findings_is_disposed
// pdd-input: (ReviewEnd::ValidResult { findings: seq![1, 2, 3] },)
// pdd-idea: A valid review with three or more findings counts as one that leaves nothing open.
// pdd-why-wrong: "One or more findings, an invalid result or a timeout: the fact is false, and the operation blocks for the owner."
pub open spec fn mutant_every_finding_disposed(end: ReviewEnd) -> bool {
    match end {
        ReviewEnd::ValidResult { findings } => findings.len() == 0 || findings.len() >= 3,
        _ => false,
    }
}
