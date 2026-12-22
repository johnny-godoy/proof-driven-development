// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, section 5: "one disposition for each review finding: accepted, rejected with the clause that allows the behavior, or deferred with a reason and a due date"
// pdd-claim: A disposition is complete exactly when it is accepted, or rejected with a clause that is not blank, or deferred with a reason that is not blank and a due date that is not past (depends on the open choices: a text with only bytes up to 0x20 is blank and does not count; a past due date is not complete; a due date of today is complete).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// A last byte that is blank changes nothing, so the predicate drops it and looks at the rest of the text.
pub open spec fn disposition_is_complete_exactly_with_its_required_content(
    disposition: Disposition,
    today: u32,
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
            disposition_is_complete_exactly_with_its_required_content(
                Disposition::Rejected { clause: clause.drop_last() },
                today,
                out,
            )
        },
        Disposition::Deferred { reason, due_day } => if due_day < today || reason.len() == 0 {
            !out
        } else if reason.last() > 0x20 {
            out
        } else {
            disposition_is_complete_exactly_with_its_required_content(
                Disposition::Deferred { reason: reason.drop_last(), due_day },
                today,
                out,
            )
        },
    }
}

proof fn lemma_by_induction(disposition: Disposition, today: u32)
    ensures
        disposition_is_complete_exactly_with_its_required_content(
            disposition,
            today,
            spec_disposition_complete(disposition, today),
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
            );
        },
        Disposition::Deferred { reason, due_day } => if reason.len() > 0 {
            lemma_by_induction(
                Disposition::Deferred { reason: reason.drop_last(), due_day },
                today,
            );
        },
    }
}

proof fn disposition_is_complete_exactly_with_its_required_content_holds(disposition: Disposition, today: u32)
    ensures
        disposition_is_complete_exactly_with_its_required_content(disposition, today, spec_disposition_complete(disposition, today)),
{
    lemma_by_induction(disposition, today);
}

} // verus!
