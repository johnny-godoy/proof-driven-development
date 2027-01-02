// pdd-mutant: facts/only_the_last_session_must_be_valid
// pdd-input: (Review::Read { sessions: seq![SessionEnd::TimedOut, SessionEnd::Valid], version: seq![1u8], findings: seq![] }, seq![1u8])
// pdd-idea: A later valid result hides the reviewer that timed out.
// pdd-why-wrong: "One of the three has no valid result: No" (proposal 0026)
pub open spec fn mutant_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& sessions.len() > 0
            &&& sessions.last() == SessionEnd::Valid
            &&& version == work
            &&& each_finding_is_settled(findings)
        },
    }
}
