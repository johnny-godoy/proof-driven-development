// pdd-mutant: facts/limit_is_checked_only_for_the_first_of_two_deferrals
// pdd-input: (OpenBlock { phase: 3, findings: seq![7, 8] }, Answer { phase: 3, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 130 } }, FindingDisposition { finding: 8, disposition: Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 131 } }] }, 100, 30)
// pdd-idea: In an answer to two findings, the disposition for the second one may be a deferral past the limit.
// pdd-why-wrong: "The due date is at most the limit that `pdd.toml` sets."
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    if block.findings.len() == 2 {
        &&& spec_repair_valid(
            OpenBlock { phase: block.phase, findings: seq![block.findings[0]] },
            answer,
            today,
            max_deferral_days,
        )
        // No due day is more than the largest `u32` after today, so this limit never refuses one.
        &&& spec_repair_valid(
            OpenBlock { phase: block.phase, findings: seq![block.findings[1]] },
            answer,
            today,
            0xffff_ffff,
        )
    } else {
        spec_repair_valid(block, answer, today, max_deferral_days)
    }
}
