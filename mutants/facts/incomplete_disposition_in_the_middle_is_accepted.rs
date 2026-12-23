// pdd-mutant: facts/incomplete_disposition_in_the_middle_is_accepted
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8, 9] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 8, disposition: Disposition::Rejected { clause: seq![] } }, FindingDisposition { finding: 9, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: With three findings, nobody checks that the disposition for the middle one is complete.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    if block.findings.len() == 3 {
        &&& spec_repair_valid(
            OpenBlock { phase: block.phase, findings: seq![block.findings[0]] },
            answer,
            today,
            max_deferral_days,
        )
        &&& count_dispositions_for(block.findings[1], answer.dispositions) == 1
        &&& spec_repair_valid(
            OpenBlock { phase: block.phase, findings: seq![block.findings[2]] },
            answer,
            today,
            max_deferral_days,
        )
    } else {
        spec_repair_valid(block, answer, today, max_deferral_days)
    }
}
