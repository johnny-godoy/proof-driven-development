// pdd-mutant: unit_loop/page_closes_when_the_code_review_can_only_ask
// pdd-input: (LoopUnit { stage: Stage::CodeReview, text: 7u64, approved: false, rounds_left: 3u32, send_backs_left: 0u32 })
// pdd-idea: When an agent has no send-back left, its finding waits for the owner, so the page with the statements closes until it is answered.
// pdd-why-wrong: "the driver marks the statements `provisional` and starts the code. It does not wait for the owner.": the owner can approve meanwhile ("You can answer while other work runs").
pub open spec fn mutant_next_work(u: LoopUnit) -> Next {
    if u.stage is CodeReview && u.send_backs_left == 0 {
        Next { approval_open: false, ..spec_next_work(u) }
    } else {
        spec_next_work(u)
    }
}
