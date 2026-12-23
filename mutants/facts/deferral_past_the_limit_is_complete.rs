// pdd-mutant: facts/deferral_past_the_limit_is_complete
// pdd-input: (Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 131 }, 100, 30)
// pdd-idea: Nobody checks the limit, so a deferral may be due on any day from today on.
// pdd-why-wrong: "The due date is at most the limit that `pdd.toml` sets."
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Deferred { reason, due_day } => has_text(reason) && today <= due_day,
        _ => spec_disposition_complete(disposition, today, max_deferral_days),
    }
}
