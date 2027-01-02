// pdd-mutant: facts/a_small_finding_keeps_the_work_open
// pdd-input: (Review::Read { sessions: seq![SessionEnd::Valid], version: seq![1u8], findings: seq![Standing::Noted] }, seq![1u8])
// pdd-idea: The old rule: any finding stops the work.
// pdd-why-wrong: "All three gave a valid result, with no finding or only small ones: Yes" (proposal 0026)
pub open spec fn mutant_every_finding_disposed(review: Review, work: Seq<u8>) -> bool {
    match review {
        Review::NoReviewer => true,
        Review::Read { sessions, version, findings } => {
            &&& sessions.len() > 0
            &&& each_session_is_valid(sessions)
            &&& version == work
            &&& findings.len() == 0
        },
    }
}
