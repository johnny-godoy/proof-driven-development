// pdd-mutant: facts/equal_number_of_dispositions_covers_each_finding
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 7, disposition: Disposition::Accepted }] }, 100)
// pdd-idea: It is enough that each disposition is for some finding and that the numbers are equal, so two dispositions for one finding cover another finding.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32) -> bool {
    &&& answer.phase == block.phase
    &&& has_text(answer.text)
    &&& block.findings.len() == answer.dispositions.len()
    &&& each_disposition_has_one_finding(answer.dispositions, block.findings)
    &&& each_disposition_is_complete(answer.dispositions, today)
}
