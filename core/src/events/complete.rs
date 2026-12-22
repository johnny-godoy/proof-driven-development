// The statements of the event filter (unit 4) determine its spec, checked by Verus: an output that satisfies every
// statement about a function at an input is the spec's output there. So any implementation that ensures the
// statements equals the spec on every input.
use vstd::prelude::*;
use crate::machine::spec::*;
use crate::events::spec::*;
use crate::statements::*;

verus! {

/// The three statements about `spec_phase_after` fix its output at every input.
pub proof fn phase_after_statements_determine_spec(filter: Filter, action: Action, out: Option<Filter>)
    requires
        ignored_step_keeps_the_phase(filter, action, out),
        acting_step_opens_the_next_phase(filter, action, out),
        acting_step_at_the_last_phase_number_gets_no_filter(filter, action, out),
    ensures
        out == spec_phase_after(filter, action),
{
}

/// The five statements about `spec_filtered_step` fix its output at every input, with `spec_step` as a fixed function.
pub proof fn filtered_step_statements_determine_spec(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts, out: FilteredStep)
    requires
        event_of_an_older_phase_is_dropped(filter, op, tag, ev, f, out),
        event_of_a_phase_never_given_is_refused(filter, op, tag, ev, f, out),
        ignored_event_of_the_live_phase_steps_and_keeps_the_filter(filter, op, tag, ev, f, out),
        acting_event_of_the_live_phase_steps_and_opens_the_next_phase(filter, op, tag, ev, f, out),
        acting_event_at_the_last_phase_number_is_refused(filter, op, tag, ev, f, out),
    ensures
        out == spec_filtered_step(filter, op, tag, ev, f),
{
}

/// Every statement of the event filter together fixes the outputs of both functions of its spec.
pub proof fn statements_determine_spec(
    filter: Filter,
    action: Action,
    phase_out: Option<Filter>,
    step_filter: Filter,
    op: Op,
    tag: Tag,
    ev: Event,
    f: Facts,
    step_out: FilteredStep,
)
    requires
        ignored_step_keeps_the_phase(filter, action, phase_out),
        acting_step_opens_the_next_phase(filter, action, phase_out),
        acting_step_at_the_last_phase_number_gets_no_filter(filter, action, phase_out),
        event_of_an_older_phase_is_dropped(step_filter, op, tag, ev, f, step_out),
        event_of_a_phase_never_given_is_refused(step_filter, op, tag, ev, f, step_out),
        ignored_event_of_the_live_phase_steps_and_keeps_the_filter(step_filter, op, tag, ev, f, step_out),
        acting_event_of_the_live_phase_steps_and_opens_the_next_phase(step_filter, op, tag, ev, f, step_out),
        acting_event_at_the_last_phase_number_is_refused(step_filter, op, tag, ev, f, step_out),
    ensures
        phase_out == spec_phase_after(filter, action),
        step_out == spec_filtered_step(step_filter, op, tag, ev, f),
{
    phase_after_statements_determine_spec(filter, action, phase_out);
    filtered_step_statements_determine_spec(step_filter, op, tag, ev, f, step_out);
}

} // verus!
