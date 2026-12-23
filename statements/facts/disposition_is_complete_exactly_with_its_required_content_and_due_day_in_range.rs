// pdd-status: frozen
// pdd-sha256: 4c7bc9df03b2e44d4ee4a7ea232e8800c1731cea4b22cadd7c02c6249ae8d0b4
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, section 5: "one disposition for each review finding: accepted, rejected with the clause that allows the behavior, or deferred with a reason and a due date"; and decisions/0009-review-answers-and-paths.md: "A deferral is due today or later, and not after the limit in pdd.toml"
// pdd-claim: A disposition is complete exactly when it is accepted, or rejected with a clause that is not blank, or deferred with a reason that is not blank and a due day from today to today plus max_deferral_days, both included (decision 0009: a blank text, with only bytes up to 0x20, counts as missing; a due day from today to the limit is accepted, both included).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// A last byte that is blank changes nothing, so the predicate drops it and looks at the rest of the text.
pub open spec fn disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(
    disposition: Disposition,
    today: u32, max_deferral_days: u32,
    out: bool,
) -> bool
    decreases
            match disposition {
                Disposition::Accepted => 0,
                Disposition::Rejected { clause } => clause.len(),
                Disposition::Deferred { reason, due_day } => reason.len(),
            },
{
    match disposition {
        Disposition::Accepted => out,
        Disposition::Rejected { clause } => if clause.len() == 0 {
            !out
        } else if clause.last() > 0x20 {
            out
        } else {
            disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(
                Disposition::Rejected { clause: clause.drop_last() },
                today,
                max_deferral_days,
                out,
            )
        },
        Disposition::Deferred { reason, due_day } => if due_day < today || due_day - today > max_deferral_days || reason.len() == 0 {
            !out
        } else if reason.last() > 0x20 {
            out
        } else {
            disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(
                Disposition::Deferred { reason: reason.drop_last(), due_day },
                today,
                max_deferral_days,
                out,
            )
        },
    }
}

proof fn lemma_by_induction(disposition: Disposition, today: u32, max_deferral_days: u32)
    ensures
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(
            disposition,
            today,
            max_deferral_days,
            spec_disposition_complete(disposition, today, max_deferral_days),
        ),
    decreases
            match disposition {
                Disposition::Accepted => 0,
                Disposition::Rejected { clause } => clause.len(),
                Disposition::Deferred { reason, due_day } => reason.len(),
            },
{
    match disposition {
        Disposition::Accepted => {},
        Disposition::Rejected { clause } => if clause.len() > 0 {
            lemma_by_induction(
                Disposition::Rejected { clause: clause.drop_last() },
                today,
                max_deferral_days,
            );
        },
        Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
            lemma_by_induction(
                Disposition::Deferred { reason: reason.drop_last(), due_day },
                today,
                max_deferral_days,
            );
        },
    }
}

proof fn disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range_holds(disposition: Disposition, today: u32, max_deferral_days: u32)
    ensures
        disposition_is_complete_exactly_with_its_required_content_and_due_day_in_range(disposition, today, max_deferral_days, spec_disposition_complete(disposition, today, max_deferral_days)),
{
    lemma_by_induction(disposition, today, max_deferral_days);
}

} // verus!
