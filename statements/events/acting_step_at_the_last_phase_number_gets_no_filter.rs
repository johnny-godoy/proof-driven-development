// pdd-status: provisional
// pdd-sha256: 53351b726ba848bf7a1de74942d88af1c2e1db53ab21c689cdebb6d328263199
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0009-driver-runs-one-operation.md: "An event from an older session or CI run never reaches `step`"
// pdd-claim: After a step that acts at phase u32::MAX the core gives no filter (None), because it would have to give a phase number twice and an event of an older source could then reach step (depends on the open choice: phase numbers never go back).
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn acting_step_at_the_last_phase_number_gets_no_filter(filter: Filter, action: Action, out: Option<Filter>) -> bool {
    !(action is Rejected) && filter.phase == u32::MAX ==> out is None
}

proof fn acting_step_at_the_last_phase_number_gets_no_filter_holds(filter: Filter, action: Action)
    ensures
        acting_step_at_the_last_phase_number_gets_no_filter(filter, action, spec_phase_after(filter, action)),
{
}

} // verus!
