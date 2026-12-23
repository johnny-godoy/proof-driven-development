// pdd-mutant: facts/limit_is_compared_with_the_due_day_itself
// pdd-input: (Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 101 }, 100, 30)
// pdd-idea: The limit is compared with the due day and not with the number of days from today, so a deferral until tomorrow is refused.
// pdd-why-wrong: "The due date is at most the limit that `pdd.toml` sets."
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Deferred { reason, due_day } => has_text(reason) && today <= due_day && due_day <= max_deferral_days,
        _ => spec_disposition_complete(disposition, today, max_deferral_days),
    }
}
