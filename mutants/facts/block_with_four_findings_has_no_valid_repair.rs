// pdd-mutant: facts/block_with_four_findings_has_no_valid_repair
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8, 9, 10] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 8, disposition: Disposition::Accepted }, FindingDisposition { finding: 9, disposition: Disposition::Accepted }, FindingDisposition { finding: 10, disposition: Disposition::Accepted }] }, 100)
// pdd-idea: A block with more than three findings can never be answered.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32) -> bool {
    block.findings.len() <= 3 && spec_repair_valid(block, answer, today)
}
