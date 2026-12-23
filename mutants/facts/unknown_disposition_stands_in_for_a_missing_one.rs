// pdd-mutant: facts/unknown_disposition_stands_in_for_a_missing_one
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 9, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: With two findings, two dispositions are enough when the first finding has one, so a disposition for an unknown finding covers the second finding.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) || (block.findings.len() == 2 && answer.dispositions.len() == 2 && spec_repair_valid(
            OpenBlock { phase: block.phase, findings: seq![block.findings[0]] },
            answer,
            today,
            max_deferral_days,
        ))
}
