// pdd-mutant: facts/review_that_timed_out_counts_as_no_reviewer
// pdd-input: (ReviewEnd::TimedOut, 3)
// pdd-idea: A reviewer session that ran out of time counts as if no reviewer session started.
// pdd-why-wrong: "A session that started and timed out or left no valid result is not clean, as proposal 0010 says." (decision 0009)
pub open spec fn mutant_every_finding_disposed(end: ReviewEnd, live_phase: u32) -> bool {
    match end {
        ReviewEnd::TimedOut => true,
        _ => spec_every_finding_disposed(end, live_phase),
    }
}
