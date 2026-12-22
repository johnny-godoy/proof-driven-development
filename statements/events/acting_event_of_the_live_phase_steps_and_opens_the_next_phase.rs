// pdd-status: provisional
// pdd-sha256: a276123dd4c2b5a48b1564b79caa437656cdbb939294ff60e458f6a78ff064ca
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0009-driver-runs-one-operation.md: "The driver drops an event from an older session or run, then calls `step` and does what the new state asks."
// pdd-claim: An event of the live phase whose step acts, below the last phase number, reaches step, and the output is that step result with the filter at the next phase number (depends on the open choice: phase numbers per operation count up by one from 0 and never go back).
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn acting_event_of_the_live_phase_steps_and_opens_the_next_phase(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts, out: FilteredStep) -> bool {
    tag.phase == filter.phase && !(spec_step(op, ev, f).action is Rejected) && filter.phase < u32::MAX ==> out == FilteredStep::Stepped { result: spec_step(op, ev, f), filter: Filter { phase: (filter.phase + 1) as u32 } }
}

proof fn acting_event_of_the_live_phase_steps_and_opens_the_next_phase_holds(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts)
    ensures
        acting_event_of_the_live_phase_steps_and_opens_the_next_phase(filter, op, tag, ev, f, spec_filtered_step(filter, op, tag, ev, f)),
{
}

} // verus!
