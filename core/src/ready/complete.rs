// The statements about each of the four checks fix its output. So an implementation that meets every statement gives
// the same answer as the spec.
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::ready::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// The outputs overlap
// ---------------------------------------------------------------------------------------------------------------------

/// Two entries overlap exactly when they agree in every part that both have.
proof fn entries_overlap_exactly_when_shared_parts_agree(first: AllowedOutput, second: AllowedOutput)
    ensures
        ({
            let a = parts_of(first);
            let b = parts_of(second);
            let shared = if a.len() <= b.len() { a.len() as int } else { b.len() as int };
            entries_overlap(first, second) <==> a.subrange(0, shared) == b.subrange(0, shared)
        }),
{
    let a = parts_of(first);
    let b = parts_of(second);
    assert(a.subrange(0, a.len() as int) =~= a);
    assert(b.subrange(0, b.len() as int) =~= b);
}

proof fn empty_second_list_overlaps_with_nothing(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    requires
        second.len() == 0,
    ensures
        !spec_outputs_overlap(first, second),
    decreases first.len(),
{
    if first.len() > 0 {
        empty_second_list_overlaps_with_nothing(first.drop_last(), second);
    }
}

proof fn one_entry_overlaps_as_its_list_does(entry: AllowedOutput, outputs: Seq<AllowedOutput>)
    ensures
        spec_outputs_overlap(seq![entry], outputs) == entry_overlaps_some(entry, outputs),
{
    reveal_with_fuel(spec_outputs_overlap, 2);
    assert(seq![entry].drop_last() =~= seq![]);
}

proof fn output_true_means_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    requires
        outputs_overlap_only_if_one_entry_starts_another(first, second, true),
    ensures
        spec_outputs_overlap(first, second),
    decreases first.len(), second.len(),
{
    let entry = first.last();
    entries_overlap_exactly_when_shared_parts_agree(entry, second.last());
    one_entry_overlaps_as_its_list_does(entry, second.drop_last());
    if !entries_overlap(entry, second.last()) {
        if outputs_overlap_only_if_one_entry_starts_another(seq![entry], second.drop_last(), true) {
            output_true_means_overlap(seq![entry], second.drop_last());
        } else {
            output_true_means_overlap(first.drop_last(), second);
        }
    }
}

proof fn output_false_means_no_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    requires
        outputs_overlap_when_one_entry_starts_another(first, second, false),
    ensures
        !spec_outputs_overlap(first, second),
    decreases first.len(), second.len(),
{
    if second.len() == 0 {
        empty_second_list_overlaps_with_nothing(first, second);
    } else if first.len() > 0 {
        let entry = first.last();
        entries_overlap_exactly_when_shared_parts_agree(entry, second.last());
        one_entry_overlaps_as_its_list_does(entry, second.drop_last());
        output_false_means_no_overlap(seq![entry], second.drop_last());
        output_false_means_no_overlap(first.drop_last(), second);
    }
}

pub proof fn outputs_overlap_statements_determine_spec(
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
    out: bool,
)
    requires
        outputs_overlap_only_if_one_entry_starts_another(first, second, out),
        outputs_overlap_when_one_entry_starts_another(first, second, out),
    ensures
        out == spec_outputs_overlap(first, second),
{
    if out {
        output_true_means_overlap(first, second);
    } else {
        output_false_means_no_overlap(first, second);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The plan is accepted
// ---------------------------------------------------------------------------------------------------------------------

proof fn last_name_of_accepted_plan_is_new(plan: Seq<PlannedOperation>)
    requires
        plan.len() > 0,
        accepted_plan_has_unique_names(plan, true),
    ensures
        !has_operation(plan.last().name, plan.drop_last()),
        accepted_plan_has_unique_names(plan.drop_last(), true),
    decreases plan.len(),
{
    if plan.len() >= 2 {
        let before = plan.drop_last();
        let last = PlannedOperation { name: plan.last().name, predecessors: seq![] };
        let other = before.drop_last().push(last);
        assert(other.drop_last() =~= before.drop_last());
        assert(other.last() == last);
        last_name_of_accepted_plan_is_new(other);
    }
}

proof fn last_predecessors_of_accepted_plan_are_earlier(plan: Seq<PlannedOperation>)
    requires
        plan.len() > 0,
        accepted_plan_lists_each_predecessor_earlier(plan, true),
    ensures
        each_name_is_in(plan.last().predecessors, plan.drop_last()),
        accepted_plan_lists_each_predecessor_earlier(plan.drop_last(), true),
    decreases plan.len(), plan.last().predecessors.len(),
{
    let last = plan.last();
    let before = plan.drop_last();
    if last.predecessors.len() > 0 {
        let wanted = last.predecessors.last();
        let fewer = PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() };
        assert(before.push(fewer).drop_last() =~= before);
        last_predecessors_of_accepted_plan_are_earlier(before.push(fewer));
        if before.last().name != wanted {
            let one = PlannedOperation { name: last.name, predecessors: seq![wanted] };
            let shorter = before.drop_last().push(one);
            assert(shorter.drop_last() =~= before.drop_last());
            last_predecessors_of_accepted_plan_are_earlier(shorter);
            assert(has_operation(wanted, before.drop_last()));
        }
    }
}

proof fn output_true_means_accepted(plan: Seq<PlannedOperation>)
    requires
        accepted_plan_has_unique_names(plan, true),
        accepted_plan_lists_each_predecessor_earlier(plan, true),
    ensures
        spec_plan_accepted(plan),
    decreases plan.len(),
{
    if plan.len() > 0 {
        last_name_of_accepted_plan_is_new(plan);
        last_predecessors_of_accepted_plan_are_earlier(plan);
        output_true_means_accepted(plan.drop_last());
    }
}

proof fn output_false_means_refused(plan: Seq<PlannedOperation>)
    requires
        refused_plan_repeats_name_or_lists_predecessor_not_earlier(plan, false),
    ensures
        !spec_plan_accepted(plan),
    decreases plan.len(), if plan.len() > 0 { plan.last().predecessors.len() } else { 0 },
{
    reveal_with_fuel(each_name_is_in, 3);
    reveal_with_fuel(spec_plan_accepted, 3);
    let last = plan.last();
    let before = plan.drop_last();
    if last.predecessors.len() == 0 {
        if refused_plan_repeats_name_or_lists_predecessor_not_earlier(before, false) {
            output_false_means_refused(before);
        } else if before.last().name != last.name {
            let shorter = before.drop_last().push(last);
            assert(shorter.drop_last() =~= before.drop_last());
            output_false_means_refused(shorter);
        }
    } else if before.len() > 0 {
        let missing = last.predecessors.last();
        let fewer = PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() };
        assert(before.push(fewer).drop_last() =~= before);
        if refused_plan_repeats_name_or_lists_predecessor_not_earlier(before.push(fewer), false) {
            output_false_means_refused(before.push(fewer));
        } else {
            let one = PlannedOperation { name: last.name, predecessors: seq![missing] };
            let shorter = before.drop_last().push(one);
            assert(shorter.drop_last() =~= before.drop_last());
            assert(one.predecessors.drop_last() =~= seq![]);
            output_false_means_refused(shorter);
        }
    }
}

pub proof fn plan_accepted_statements_determine_spec(plan: Seq<PlannedOperation>, out: bool)
    requires
        accepted_plan_has_unique_names(plan, out),
        accepted_plan_lists_each_predecessor_earlier(plan, out),
        refused_plan_repeats_name_or_lists_predecessor_not_earlier(plan, out),
    ensures
        out == spec_plan_accepted(plan),
{
    if out {
        output_true_means_accepted(plan);
    } else {
        output_false_means_refused(plan);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// All predecessors are Done
// ---------------------------------------------------------------------------------------------------------------------

proof fn output_true_means_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>)
    requires
        predecessors_are_done_only_if_each_is_done_and_merged(predecessors, statuses, true),
    ensures
        spec_predecessors_done(predecessors, statuses),
    decreases predecessors.len(), statuses.len(),
{
    reveal_with_fuel(each_status_is_finished, 3);
    if predecessors.len() > 0 {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        output_true_means_predecessors_done(predecessors.drop_last(), statuses);
        if status.name != name {
            output_true_means_predecessors_done(seq![name], before);
            assert(seq![name].last() == name);
        } else if before.len() > 0 {
            let shorter = before.drop_last().push(status);
            assert(shorter.drop_last() =~= before.drop_last());
            output_true_means_predecessors_done(seq![name], shorter);
            assert(seq![name].last() == name);
        }
    }
}

proof fn output_false_means_predecessors_not_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>)
    requires
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(predecessors, statuses, false),
    ensures
        !spec_predecessors_done(predecessors, statuses),
    decreases predecessors.len(), statuses.len(),
{
    reveal_with_fuel(spec_predecessors_done, 3);
    reveal_with_fuel(each_status_is_finished, 3);
    let name = predecessors.last();
    let status = statuses.last();
    let before = statuses.drop_last();
    assert(seq![name].drop_last() =~= seq![]);
    if predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(predecessors.drop_last(), statuses, false) {
        output_false_means_predecessors_not_done(predecessors.drop_last(), statuses);
    } else if statuses.len() > 0 {
        if status.name != name {
            output_false_means_predecessors_not_done(seq![name], before);
        } else if is_finished(status) && (before.last().name != name || is_finished(before.last())) {
            let shorter = before.drop_last().push(status);
            assert(shorter.drop_last() =~= before.drop_last());
            output_false_means_predecessors_not_done(seq![name], shorter);
        }
    }
}

pub proof fn predecessors_done_statements_determine_spec(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
    out: bool,
)
    requires
        predecessors_are_done_only_if_each_is_done_and_merged(predecessors, statuses, out),
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(predecessors, statuses, out),
    ensures
        out == spec_predecessors_done(predecessors, statuses),
{
    if out {
        output_true_means_predecessors_done(predecessors, statuses);
    } else {
        output_false_means_predecessors_not_done(predecessors, statuses);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// There is free capacity
// ---------------------------------------------------------------------------------------------------------------------

proof fn one_holder_blocks_when_its_outputs_overlap(operation: OperationOutputs, holder: OperationOutputs)
    ensures
        no_other_holder_overlaps(operation, seq![holder]) <==> (holder.name == operation.name
            || !spec_outputs_overlap(operation.outputs, holder.outputs)),
{
    reveal_with_fuel(no_other_holder_overlaps, 2);
    assert(seq![holder].drop_last() =~= seq![]);
}

proof fn output_true_means_no_other_holder_overlaps(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
)
    requires
        nothing_starts_on_files_that_another_operation_holds(
            operation,
            running_sessions,
            session_limit,
            holders,
            true,
        ),
    ensures
        no_other_holder_overlaps(operation, holders),
    decreases holders.len(), if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    if holders.len() > 0 {
        let holder = holders.last();
        output_true_means_no_other_holder_overlaps(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
        );
        if holder.outputs.len() == 0 {
            empty_second_list_overlaps_with_nothing(operation.outputs, holder.outputs);
        } else if holder.name != operation.name && operation.outputs.len() > 0 {
            let entry = operation.outputs.last();
            let one = OperationOutputs { name: operation.name, outputs: seq![entry] };
            let fewer = OperationOutputs { name: operation.name, outputs: operation.outputs.drop_last() };
            let shorter = OperationOutputs { name: holder.name, outputs: holder.outputs.drop_last() };
            entries_overlap_exactly_when_shared_parts_agree(entry, holder.outputs.last());
            one_entry_overlaps_as_its_list_does(entry, shorter.outputs);
            one_holder_blocks_when_its_outputs_overlap(one, shorter);
            one_holder_blocks_when_its_outputs_overlap(fewer, holder);
            output_true_means_no_other_holder_overlaps(one, running_sessions, session_limit, seq![shorter]);
            output_true_means_no_other_holder_overlaps(fewer, running_sessions, session_limit, seq![holder]);
        }
    }
}

proof fn output_false_means_limit_reached_or_other_holder_overlaps(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
)
    requires
        operation_waits_only_for_the_session_limit_or_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            false,
        ),
    ensures
        running_sessions >= session_limit || !no_other_holder_overlaps(operation, holders),
    decreases holders.len(), if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    if running_sessions < session_limit {
        let holder = holders.last();
        if operation_waits_only_for_the_session_limit_or_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
            false,
        ) {
            output_false_means_limit_reached_or_other_holder_overlaps(
                operation,
                running_sessions,
                session_limit,
                holders.drop_last(),
            );
        } else {
            let entry = operation.outputs.last();
            let one = OperationOutputs { name: operation.name, outputs: seq![entry] };
            let fewer = OperationOutputs { name: operation.name, outputs: operation.outputs.drop_last() };
            let shorter = OperationOutputs { name: holder.name, outputs: holder.outputs.drop_last() };
            entries_overlap_exactly_when_shared_parts_agree(entry, holder.outputs.last());
            one_entry_overlaps_as_its_list_does(entry, shorter.outputs);
            one_holder_blocks_when_its_outputs_overlap(one, shorter);
            one_holder_blocks_when_its_outputs_overlap(fewer, holder);
            if !entries_overlap(entry, holder.outputs.last()) {
                if operation_waits_only_for_the_session_limit_or_another_holder(
                    one,
                    running_sessions,
                    session_limit,
                    seq![shorter],
                    false,
                ) {
                    output_false_means_limit_reached_or_other_holder_overlaps(
                        one,
                        running_sessions,
                        session_limit,
                        seq![shorter],
                    );
                } else {
                    output_false_means_limit_reached_or_other_holder_overlaps(
                        fewer,
                        running_sessions,
                        session_limit,
                        seq![holder],
                    );
                }
            }
        }
    }
}

pub proof fn free_capacity_statements_determine_spec(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
    out: bool,
)
    requires
        nothing_starts_at_or_above_the_session_limit(operation, running_sessions, session_limit, holders, out),
        nothing_starts_on_files_that_another_operation_holds(
            operation,
            running_sessions,
            session_limit,
            holders,
            out,
        ),
        operation_waits_only_for_the_session_limit_or_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            out,
        ),
    ensures
        out == spec_free_capacity(operation, running_sessions, session_limit, holders),
{
    if out {
        output_true_means_no_other_holder_overlaps(operation, running_sessions, session_limit, holders);
    } else {
        output_false_means_limit_reached_or_other_holder_overlaps(
            operation,
            running_sessions,
            session_limit,
            holders,
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// All four checks
// ---------------------------------------------------------------------------------------------------------------------

/// The statements fix the output of each of the four checks.
pub proof fn statements_determine_spec(
    plan: Seq<PlannedOperation>,
    plan_accepted: bool,
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
    predecessors_done: bool,
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
    outputs_overlap: bool,
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
    free_capacity: bool,
)
    requires
        accepted_plan_has_unique_names(plan, plan_accepted),
        accepted_plan_lists_each_predecessor_earlier(plan, plan_accepted),
        refused_plan_repeats_name_or_lists_predecessor_not_earlier(plan, plan_accepted),
        predecessors_are_done_only_if_each_is_done_and_merged(predecessors, statuses, predecessors_done),
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(predecessors, statuses, predecessors_done),
        outputs_overlap_only_if_one_entry_starts_another(first, second, outputs_overlap),
        outputs_overlap_when_one_entry_starts_another(first, second, outputs_overlap),
        nothing_starts_at_or_above_the_session_limit(
            operation,
            running_sessions,
            session_limit,
            holders,
            free_capacity,
        ),
        nothing_starts_on_files_that_another_operation_holds(
            operation,
            running_sessions,
            session_limit,
            holders,
            free_capacity,
        ),
        operation_waits_only_for_the_session_limit_or_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            free_capacity,
        ),
    ensures
        plan_accepted == spec_plan_accepted(plan),
        predecessors_done == spec_predecessors_done(predecessors, statuses),
        outputs_overlap == spec_outputs_overlap(first, second),
        free_capacity == spec_free_capacity(operation, running_sessions, session_limit, holders),
{
    plan_accepted_statements_determine_spec(plan, plan_accepted);
    predecessors_done_statements_determine_spec(predecessors, statuses, predecessors_done);
    outputs_overlap_statements_determine_spec(first, second, outputs_overlap);
    free_capacity_statements_determine_spec(operation, running_sessions, session_limit, holders, free_capacity);
}

} // verus!
