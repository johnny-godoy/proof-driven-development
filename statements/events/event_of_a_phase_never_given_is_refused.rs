// pdd-status: provisional
// pdd-sha256: fa7b884c66f4e147b698e18491b12d034b4f21017eddbf68f016ca214557cd30
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "So the driver tags each event with the session or CI run it comes from, and drops an event from an older session or CI run before it reaches the state machine."
// pdd-claim: An event whose tag names a phase after the live phase is refused with the reason that the phase was never given (depends on the open choice: a tag after the live phase is refused rather than dropped).
use vstd::prelude::*;

verus! {

use crate::machine::spec::*;
use crate::events::spec::*;

pub open spec fn event_of_a_phase_never_given_is_refused(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts, out: FilteredStep) -> bool {
    tag.phase > filter.phase ==> out == FilteredStep::Refused { reason: Refusal::PhaseNeverGiven }
}

proof fn event_of_a_phase_never_given_is_refused_holds(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts)
    ensures
        event_of_a_phase_never_given_is_refused(filter, op, tag, ev, f, spec_filtered_step(filter, op, tag, ev, f)),
{
}

} // verus!
