// pdd-mutant: facts/last_disposition_for_same_finding_wins
// pdd-input: (OpenBlock { phase: 3, findings: seq![7] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Rejected { clause: seq![b'o', b'k'] } }, FindingDisposition { finding: 7, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: When the last two dispositions are for the same finding, the later one replaces the earlier one.
// pdd-why-wrong: "Two decisions for one finding make the answer invalid: Yes." (decision 0009)
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    let count = answer.dispositions.len();
    spec_repair_valid(block, answer, today, max_deferral_days) || (count >= 2 && answer.dispositions[count - 2].finding
        == answer.dispositions[count - 1].finding && spec_repair_valid(
        block,
        Answer {
            phase: answer.phase,
            text: answer.text,
            dispositions: answer.dispositions.drop_last().drop_last().push(answer.dispositions.last()),
        },
        today,
        max_deferral_days,
    ))
}
