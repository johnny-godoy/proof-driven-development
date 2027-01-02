// pdd-mutant: facts/only_the_last_finding_must_be_settled
// pdd-input: (Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![Standing::Open, Standing::Fixed] }, seq![1u8])
// pdd-idea: Only the newest finding is looked at.
// pdd-why-wrong: "A serious finding has no decision: No" (proposal 0026)
pub open spec fn mutant_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& sessions.len() > 0
            &&& each_session_is_valid(sessions)
            &&& version == work
            &&& findings.len() > 0 ==> each_finding_is_settled(seq![findings.last()])
        },
    }
}
