// pdd-mutant: facts/reason_of_only_lowest_visible_byte_is_blank
// pdd-input: (Disposition::Deferred { reason: seq![b' ', b'!', b' '], due_day: 101 }, 100, 30)
// pdd-idea: The byte 0x21 (`!`) counts as blank, so a reason whose one visible byte is `!` is refused.
// pdd-why-wrong: "A blank text counts as a missing text: Yes." (decision 0009); `!` is a visible character, so this reason is not blank
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Deferred { reason, due_day } => spec_disposition_complete(disposition, today, max_deferral_days)
            && !(reason.len() == 3 && reason[0] <= 0x21 && reason[1] <= 0x21 && reason[2] <= 0x21),
        _ => spec_disposition_complete(disposition, today, max_deferral_days),
    }
}
