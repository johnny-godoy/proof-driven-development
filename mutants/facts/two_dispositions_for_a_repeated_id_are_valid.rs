// pdd-mutant: facts/two_dispositions_for_a_repeated_id_are_valid
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 7] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 7, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: When a block has the same finding id twice, it accepts two dispositions for that id, one for each finding.
// pdd-why-wrong: "Two decisions for one finding make the answer invalid: Yes." and "One decision for a repeated number settles every finding with that number." (decision 0009)
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) || (block.findings.len() == 2 && answer.dispositions.len() == 2 && block.findings[0] == block.findings[1]
        && answer.dispositions[0].finding == block.findings[0] && spec_repair_valid(
        block,
        Answer { phase: answer.phase, text: answer.text, dispositions: seq![answer.dispositions[1]] },
        today,
        max_deferral_days,
    ))
}
