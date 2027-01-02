// pdd-mutant: facts/an_accepted_finding_counts_as_settled
// pdd-input: (Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![Standing::Accepted] }, seq![1u8])
// pdd-idea: A decision is enough, also when it asks for a fix.
// pdd-why-wrong: "A finding was accepted, and no check of the fixes ran after that: No" (proposal 0026)
pub open spec fn mutant_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& sessions.len() > 0
            &&& each_session_is_valid(sessions)
            &&& version == work
            &&& findings.len() > 0 ==> (findings.last() == Standing::Accepted || each_finding_is_settled(findings))
        },
    }
}
