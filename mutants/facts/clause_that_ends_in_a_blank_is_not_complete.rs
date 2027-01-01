// pdd-mutant: facts/clause_that_ends_in_a_blank_is_not_complete
// pdd-input: (Disposition::Rejected { clause: seq![b'o', b'k', b'\n'] }, 100, 30)
// pdd-idea: Only the last byte of a clause decides whether it is blank, so a clause that ends in a newline is refused.
// pdd-why-wrong: "one disposition for each review finding: accepted, rejected with the clause that allows the behavior, or deferred with a reason and a due date"
pub open spec fn mutant_disposition_complete(disposition: Disposition, today: u32, max_deferral_days: u32) -> bool {
    match disposition {
        Disposition::Rejected { clause } => clause.len() > 0 && clause.last() > 0x20,
        _ => spec_disposition_complete(disposition, today, max_deferral_days),
    }
}
