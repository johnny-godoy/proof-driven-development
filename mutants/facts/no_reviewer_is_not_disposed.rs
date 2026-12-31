// pdd-mutant: facts/no_reviewer_is_not_disposed
// pdd-input: (ReviewEnd::NoReviewer, 3)
// pdd-idea: When no reviewer session started, the fact is false and the operation blocks.
// pdd-why-wrong: "With no reviewer there are no findings, so the operation may become Done." (decision 0009)
pub open spec fn mutant_every_finding_disposed(end: ReviewEnd, live_phase: u32) -> bool {
    match end {
        ReviewEnd::NoReviewer => false,
        _ => spec_every_finding_disposed(end, live_phase),
    }
}
