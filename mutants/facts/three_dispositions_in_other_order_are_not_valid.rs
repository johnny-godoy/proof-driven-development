// pdd-mutant: facts/three_dispositions_in_other_order_are_not_valid
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8, 9] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 9, disposition: Disposition::Accepted }, FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 8, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: An answer to three findings is refused when its dispositions are not in the order of the findings.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    &&& spec_repair_valid(block, answer, today, max_deferral_days)
    &&& block.findings.len() == 3 ==> {
        &&& answer.dispositions[0].finding == block.findings[0]
        &&& answer.dispositions[1].finding == block.findings[1]
        &&& answer.dispositions[2].finding == block.findings[2]
    }
}
