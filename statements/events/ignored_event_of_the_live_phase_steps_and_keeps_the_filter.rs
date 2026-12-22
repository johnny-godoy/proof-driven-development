// pdd-status: provisional
// pdd-sha256: 6e4c1bba0d3f75a02698c173373fa16633a316569539bd6ec6f425d75e013660
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "A Planned, Done or Cancelled operation ignores every event that its rows do not list. Ignored means the operation stays exactly as it is and the driver does nothing."
// pdd-claim: An event of the live phase that the state machine ignores reaches step, and the output is that step result with the filter unchanged.
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn ignored_event_of_the_live_phase_steps_and_keeps_the_filter(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts, out: FilteredStep) -> bool {
    tag.phase == filter.phase && spec_step(op, ev, f).action is Rejected ==> out == FilteredStep::Stepped { result: spec_step(op, ev, f), filter: filter }
}

proof fn ignored_event_of_the_live_phase_steps_and_keeps_the_filter_holds(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts)
    ensures
        ignored_event_of_the_live_phase_steps_and_keeps_the_filter(filter, op, tag, ev, f, spec_filtered_step(filter, op, tag, ev, f)),
{
}

} // verus!
