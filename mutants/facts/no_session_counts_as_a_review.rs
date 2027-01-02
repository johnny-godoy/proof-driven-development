// pdd-mutant: facts/no_session_counts_as_a_review
// pdd-input: (Review::Read { sessions: seq![], version: seq![1u8], findings: seq![] }, seq![1u8])
// pdd-idea: A review with no session at all has no invalid result, so it passes.
// pdd-why-wrong: "All three gave a valid result" (proposal 0026)
pub open spec fn mutant_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& each_session_is_valid(sessions)
            &&& version == work
            &&& each_finding_is_settled(findings)
        },
    }
}
