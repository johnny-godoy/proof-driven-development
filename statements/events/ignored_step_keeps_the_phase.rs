// pdd-status: provisional
// pdd-sha256: ba08770130a6cca4710f8c1032c22cecbb909e0853c5908444b73b09dd5b76d4
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "A Planned, Done or Cancelled operation ignores every event that its rows do not list. Ignored means the operation stays exactly as it is and the driver does nothing."
// pdd-claim: After a step whose action is Rejected (ignored), the filter is the same filter: the phase stays.
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn ignored_step_keeps_the_phase(filter: Filter, action: Action, out: Option<Filter>) -> bool {
    action is Rejected ==> out == Some(filter)
}

proof fn ignored_step_keeps_the_phase_holds(filter: Filter, action: Action)
    ensures
        ignored_step_keeps_the_phase(filter, action, spec_phase_after(filter, action)),
{
}

} // verus!
