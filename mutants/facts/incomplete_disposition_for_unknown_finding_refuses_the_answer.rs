// pdd-mutant: facts/incomplete_disposition_for_unknown_finding_refuses_the_answer
// pdd-input: (OpenBlock { phase: 3, findings: seq![7] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 9, disposition: Disposition::Rejected { clause: seq![] } }] }, 100, 30)
// pdd-idea: The last disposition must be complete also when it is for a finding that the block does not have.
// pdd-why-wrong: "It ignores a decision for a finding that the block does not have, complete or not." (decision 0009)
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) && (answer.dispositions.len() == 0 || spec_disposition_complete(
        answer.dispositions.last().disposition,
        today,
        max_deferral_days,
    ))
}
