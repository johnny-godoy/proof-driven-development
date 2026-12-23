// pdd-mutant: facts/last_accepted_day_wraps_around_at_the_largest_day
// pdd-input: (Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 0xffff_ffff }, 0xffff_fff0, 30)
// pdd-idea: The sum of today and the limit wraps around at the largest `u32`, so a deferral within the limit is refused near that day.
// pdd-why-wrong: "The due date is at most the limit that `pdd.toml` sets."
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Deferred { reason, due_day } => has_text(reason) && today <= due_day
            && due_day <= (today + max_deferral_days) % 0x1_0000_0000,
        _ => spec_disposition_complete(disposition, today, max_deferral_days),
    }
}
