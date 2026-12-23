// pdd-mutant: facts/finding_in_the_middle_needs_no_disposition
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8, 9] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 9, disposition: Disposition::Accepted }] }, 100)
// pdd-idea: With three findings, the middle one may stay without a disposition.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32) -> bool {
    spec_repair_valid(block, answer, today) || (block.findings.len() == 3 && spec_repair_valid(
        OpenBlock { phase: block.phase, findings: seq![block.findings[0], block.findings[2]] },
        answer,
        today,
    ))
}
