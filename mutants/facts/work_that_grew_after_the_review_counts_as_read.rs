// pdd-mutant: facts/work_that_grew_after_the_review_counts_as_read
// pdd-input: (Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![] }, seq![1u8, 2u8])
// pdd-idea: A name of the work that starts like the read one is enough.
// pdd-why-wrong: "A review or a check is about another version, with a change that nobody checked: No" (proposal 0026)
pub open spec fn mutant_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& sessions.len() > 0
            &&& each_session_is_valid(sessions)
            &&& version.len() <= work.len() && version == work.take(version.len() as int)
            &&& each_finding_is_settled(findings)
        },
    }
}
