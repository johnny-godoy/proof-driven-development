// pdd-mutant: facts/incomplete_disposition_in_the_middle_is_accepted
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8, 9] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }, FindingDisposition { finding: 8, disposition: Disposition::Rejected { clause: seq![] } }, FindingDisposition { finding: 9, disposition: Disposition::Accepted }] }, 100)
// pdd-idea: With three dispositions, nobody checks that the middle one is complete.
// pdd-why-wrong: "'Repair valid' is true exactly when the answer names the open block and gives each of its findings exactly one complete disposition"
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32) -> bool {
    &&& answer.phase == block.phase
    &&& has_text(answer.text)
    &&& each_finding_has_one_disposition(block.findings, answer.dispositions)
    &&& each_disposition_has_one_finding(answer.dispositions, block.findings)
    &&& if answer.dispositions.len() == 3 {
        &&& spec_disposition_complete(answer.dispositions[0].disposition, today)
        &&& spec_disposition_complete(answer.dispositions[2].disposition, today)
    } else {
        each_disposition_is_complete(answer.dispositions, today)
    }
}
