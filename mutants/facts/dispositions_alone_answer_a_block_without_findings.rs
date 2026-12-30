// pdd-mutant: facts/dispositions_alone_answer_a_block_without_findings
// pdd-input: (OpenBlock { phase: 3, findings: seq![] }, Answer { phase: 3, text: seq![], dispositions: seq![FindingDisposition { finding: 9, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: A block with no findings accepts an answer with no text when the answer has a disposition.
// pdd-why-wrong: "The text is needed only when the block has no findings." and "A block with no review findings needs only a text: Yes." (decision 0009)
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) || (answer.phase == block.phase && block.findings.len() == 0 && answer.dispositions.len() > 0)
}
