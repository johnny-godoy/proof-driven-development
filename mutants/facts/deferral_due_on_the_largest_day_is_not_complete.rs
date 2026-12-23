// pdd-mutant: facts/deferral_due_on_the_largest_day_is_not_complete
// pdd-input: (Disposition::Deferred { reason: seq![b'o', b'k'], due_day: 0xffff_ffff }, 100)
// pdd-idea: The largest day number is read as no due date, so a deferral until that day is refused.
// pdd-why-wrong: "one disposition for each review finding: accepted, rejected with the clause that allows the behavior, or deferred with a reason and a due date"
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32) -> bool {
    match disposition {
        Disposition::Deferred { reason, due_day } => due_day != 0xffff_ffff && spec_disposition_complete(disposition, today),
        _ => spec_disposition_complete(disposition, today),
    }
}
