// pdd-mutant: facts/blank_text_is_refused_although_each_finding_is_decided
// pdd-input: (OpenBlock { phase: 3, findings: seq![7] }, Answer { phase: 3, text: seq![b' '], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: Each answer needs a text that is not blank, also when each finding has a complete disposition.
// pdd-why-wrong: "The text is needed only when the block has no findings." (decision 0009)
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) && has_text(answer.text)
}
