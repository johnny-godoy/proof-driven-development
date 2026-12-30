// pdd-mutant: facts/deferral_until_the_last_day_of_the_limit_is_not_complete
// pdd-input: (Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 130 }, 100, 30)
// pdd-idea: The limit excludes its last day, so a deferral due exactly the limit after today is refused.
// pdd-why-wrong: "From today to the limit, both included." (decision 0009)
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Deferred { reason, due_day } => has_text(reason) && today <= due_day && due_day - today < max_deferral_days,
        _ => spec_disposition_complete(disposition, today, max_deferral_days),
    }
}
