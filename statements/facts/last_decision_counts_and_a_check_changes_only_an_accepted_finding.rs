// pdd-status: red
// pdd-sha256: none
// pdd-method-commit: 1b87eac00f24b30767cf62b6a758643e4283c448
// pdd-stale: false
// pdd-source: proposals/0026-one-review-then-a-check-of-the-fixes.md, part 3: "Then one session gets the accepted findings and the difference since the reviewed commit, and answers only this: 1. Is each accepted finding fixed?"; "A "no" to the first, or a serious new fault from the fix, stops the task and asks you."; "When a task is finished": "The check says "not fixed", and you postponed or rejected that finding after it"; and part 2: "Until you merge, you can turn it into a task with a date."
// pdd-claim: After a decision of the owner, a finding stands where this decision says, wherever it stood before: accepted, rejected or postponed. When the check says that a finding is fixed, an accepted one is fixed then. When it says that a finding is not fixed, an accepted or a fixed one is open then. The check changes no other finding, so it never settles one without a decision of the owner.
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

pub open spec fn last_decision_counts_and_a_check_changes_only_an_accepted_finding(standing: Standing, event: FindingEvent, out: Standing) -> bool {
    match event {
        FindingEvent::CheckSaysFixed => if standing is Accepted { out is Fixed } else { out == standing },
        FindingEvent::CheckSaysNotFixed => if standing is Accepted || standing is Fixed { out is Open } else { out == standing },
        FindingEvent::OwnerAccepts => out is Accepted,
        FindingEvent::OwnerRejects => out is Rejected,
        FindingEvent::OwnerPostpones => out is Postponed,
    }
}

proof fn last_decision_counts_and_a_check_changes_only_an_accepted_finding_holds(standing: Standing, event: FindingEvent)
    ensures
        last_decision_counts_and_a_check_changes_only_an_accepted_finding(standing, event, spec_standing_after(standing, event)),
{
}

} // verus!
