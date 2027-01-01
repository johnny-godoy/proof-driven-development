use vstd::prelude::*;
use crate::machine::spec::*;
use crate::events::spec::*;
use crate::statements::*;

verus! {

/// The filter after a step with the action `action`: an ignored step keeps the phase, a step that acts opens the
/// next phase, and at `u32::MAX` a step that acts gets no filter.
pub fn phase_after(filter: Filter, action: &Action) -> (r: Option<Filter>)
    ensures
        ignored_step_keeps_the_phase(filter, *action, r),
        acting_step_opens_the_next_phase(filter, *action, r),
        acting_step_at_the_last_phase_number_gets_no_filter(filter, *action, r),
{
    match action {
        Action::Rejected => Some(filter),
        _ => if filter.phase < u32::MAX {
            Some(Filter { phase: filter.phase + 1 })
        } else {
            None
        },
    }
}

/// Drops an event of an older phase, refuses an event of a phase never given, and steps an event of the live phase,
/// giving the step result and the filter after it in one value.
pub fn filtered_step(filter: Filter, op: Op, tag: Tag, ev: Event, f: Facts) -> (r: FilteredStep)
    ensures
        event_of_an_older_phase_is_dropped(filter, op, tag, ev, f, r),
        event_of_a_phase_never_given_is_refused(filter, op, tag, ev, f, r),
        ignored_event_of_the_live_phase_steps_and_keeps_the_filter(filter, op, tag, ev, f, r),
        acting_event_of_the_live_phase_steps_and_opens_the_next_phase(filter, op, tag, ev, f, r),
        acting_event_at_the_last_phase_number_is_refused(filter, op, tag, ev, f, r),
{
    if tag.phase < filter.phase {
        return FilteredStep::Dropped;
    }
    if tag.phase > filter.phase {
        return FilteredStep::Refused { reason: Refusal::PhaseNeverGiven };
    }
    let ghost (op0, ev0, f0) = (op, ev, f);
    let s = crate::machine::step::step(op, ev, f);
    proof {
        crate::machine::complete::statements_determine_spec(op0, ev0, f0, s);
    }
    match phase_after(filter, &s.action) {
        Some(next) => FilteredStep::Stepped { result: s, filter: next },
        None => FilteredStep::Refused { reason: Refusal::NoNextPhaseNumber },
    }
}

} // verus!
