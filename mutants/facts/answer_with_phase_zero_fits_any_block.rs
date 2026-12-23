// pdd-mutant: facts/answer_with_phase_zero_fits_any_block
// pdd-input: (OpenBlock { phase: 4294967295, findings: seq![7] }, Answer { phase: 0, text: seq![b'o', b'k'], dispositions: seq![FindingDisposition { finding: 7, disposition: Disposition::Accepted }] }, 100, 30)
// pdd-idea: The phase 0 in an answer means the open block, whatever its phase is.
// pdd-why-wrong: "The core gets the event 'Answer or repair applied' with that phase, so an answer to an old block is dropped."
pub open spec fn mutant_repair_valid(block: OpenBlock, answer: Answer, today: u32, max_deferral_days: u32) -> bool {
    spec_repair_valid(block, answer, today, max_deferral_days) || (answer.phase == 0 && spec_repair_valid(
        block,
        Answer { phase: block.phase, text: answer.text, dispositions: answer.dispositions },
        today,
        max_deferral_days,
    ))
}
