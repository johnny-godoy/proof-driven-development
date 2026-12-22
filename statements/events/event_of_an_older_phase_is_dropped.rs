// pdd-status: provisional
// pdd-sha256: 913b7393e4254eefa921d10ffcca183305eebd6ec88f0f2e181c4b5e99531490
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "So the driver tags each event with the session or CI run it comes from, and drops an event from an older session or CI run before it reaches the state machine."
// pdd-claim: An event whose tag names a phase before the live phase is dropped, with no step result and no change to the filter.
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn event_of_an_older_phase_is_dropped(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts, out: FilteredStep) -> bool {
    tag.phase < filter.phase ==> out == FilteredStep::Dropped
}

proof fn event_of_an_older_phase_is_dropped_holds(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts)
    ensures
        event_of_an_older_phase_is_dropped(filter, op, tag, ev, f, spec_filtered_step(filter, op, tag, ev, f)),
{
}

} // verus!
