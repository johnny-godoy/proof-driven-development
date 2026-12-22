// pdd-status: frozen
// pdd-sha256: bd0bccfa9ab2fa59acd6fbcb2a6859a73fa597b51da204d73e9925db0ec504b8
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0009-driver-runs-one-operation.md: "An event from an older session or CI run never reaches `step`"
// pdd-claim: After a step that acts at phase u32::MAX the core gives no filter (None), because it would have to give a phase number twice and an event of an older source could then reach step (decision 0008: phase numbers never go back).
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
