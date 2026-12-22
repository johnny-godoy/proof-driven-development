// pdd-status: provisional
// pdd-sha256: 0a638750a1cba1986760f04bfa6b48c8324db57d804a177f85a19c2b1dda1d0d
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0009-driver-runs-one-operation.md: "An event from an older session or CI run never reaches `step`"
// pdd-claim: An event of the live phase whose step acts at phase u32::MAX is refused with the reason that no next phase number exists, and the step is not applied (depends on the open choice: phase numbers never go back).
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn acting_event_at_the_last_phase_number_is_refused(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts, out: FilteredStep) -> bool {
    tag.phase == filter.phase && !(spec_step(op, ev, f).action is Rejected) && filter.phase == u32::MAX ==> out == FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber }
}

proof fn acting_event_at_the_last_phase_number_is_refused_holds(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts)
    ensures
        acting_event_at_the_last_phase_number_is_refused(filter, op, tag, ev, f, spec_filtered_step(filter, op, tag, ev, f)),
{
}

} // verus!
