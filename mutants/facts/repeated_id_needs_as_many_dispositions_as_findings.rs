// pdd-mutant: facts/repeated_id_needs_as_many_dispositions_as_findings
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 7] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: An answer needs at least as many dispositions as the block has findings, so one disposition does not settle a repeated id.
// pdd-why-wrong: "One decision for a repeated number settles every finding with that number." (decision 0009)
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) && block.findings.len() <= answer.dispositions.len()
}
