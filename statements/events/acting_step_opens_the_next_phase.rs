// pdd-status: provisional
// pdd-sha256: 9e31117eff8bb0f1f932eade3e0736e1be364910945d4b0ac9bfd2155cdba33e
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "Ready | The schedule assigns a slot | The position has free capacity | Running | Create the worktree, start a session with the brief"
// pdd-claim: After a step that acts (any action but Rejected) below the last phase number, the filter moves to the phase one higher (depends on the open choice: phase numbers per operation count up by one from 0 and never go back).
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn acting_step_opens_the_next_phase(filter: Filter, action: Action, out: Option<Filter>) -> bool {
    !(action is Rejected) && filter.phase < u32::MAX ==> out == Some(Filter { phase: (filter.phase + 1) as u32 })
}

proof fn acting_step_opens_the_next_phase_holds(filter: Filter, action: Action)
    ensures
        acting_step_opens_the_next_phase(filter, action, spec_phase_after(filter, action)),
{
}

} // verus!
