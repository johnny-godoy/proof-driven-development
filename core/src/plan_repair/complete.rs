// The statements about each of the three rules fix its output. So code that meets every statement gives the same answer
// as the spec.
use vstd::prelude::*;
use crate::plan_repair::spec::*;
use crate::ready::spec::*;
use crate::statements::*;

verus! {

proof fn one_task_is_kept_as_it_is_found(old: Task, after: Seq<Task>, stuck: Name)
    ensures
        spec_tasks_kept(seq![old], after, stuck) == is_kept_in(old, after, stuck),
{
    reveal_with_fuel(spec_tasks_kept, 2);
    assert(seq![old].drop_last() =~= seq![]);
}

proof fn output_true_means_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    requires
        old_tasks_are_kept_only_with_their_files_and_all_their_waits(before, after, stuck, true),
    ensures
        spec_tasks_kept(before, after, stuck),
    decreases before.len(), after.len(),
{
    if before.len() > 0 {
        let old = before.last();
        output_true_means_kept(before.drop_last(), after, stuck);
        if !is_same_task(old, after.last(), stuck) {
            output_true_means_kept(seq![old], after.drop_last(), stuck);
            one_task_is_kept_as_it_is_found(old, after.drop_last(), stuck);
        }
    }
}

proof fn output_false_means_not_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    requires
        old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before, after, stuck, false),
    ensures
        !spec_tasks_kept(before, after, stuck),
    decreases before.len(), after.len(),
{
    let old = before.last();
    if old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before.drop_last(), after, stuck, false) {
        output_false_means_not_kept(before.drop_last(), after, stuck);
    } else if after.len() > 0 {
        output_false_means_not_kept(seq![old], after.drop_last(), stuck);
        one_task_is_kept_as_it_is_found(old, after.drop_last(), stuck);
    }
}

pub proof fn tasks_kept_statements_determine_spec(before: Seq<Task>, after: Seq<Task>, stuck: Name, out: bool)
    requires
        old_tasks_are_kept_only_with_their_files_and_all_their_waits(before, after, stuck, out),
        old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before, after, stuck, out),
    ensures
        out == spec_tasks_kept(before, after, stuck),
{
    if out {
        output_true_means_kept(before, after, stuck);
    } else {
        output_false_means_not_kept(before, after, stuck);
    }
}

proof fn one_name_is_listed_as_it_is_found(name: Name, list: Seq<Name>)
    ensures
        spec_all_listed(seq![name], list) == is_listed(name, list),
{
    reveal_with_fuel(spec_all_listed, 2);
    assert(seq![name].drop_last() =~= seq![]);
}

proof fn output_true_means_listed(names: Seq<Name>, list: Seq<Name>)
    requires
        names_count_as_listed_only_if_the_list_has_each_one(names, list, true),
    ensures
        spec_all_listed(names, list),
    decreases names.len(), list.len(),
{
    if names.len() > 0 {
        output_true_means_listed(names.drop_last(), list);
        if list.last() != names.last() {
            output_true_means_listed(seq![names.last()], list.drop_last());
            one_name_is_listed_as_it_is_found(names.last(), list.drop_last());
        }
    }
}

proof fn output_false_means_not_listed(names: Seq<Name>, list: Seq<Name>)
    requires
        names_count_as_not_listed_only_if_the_list_lacks_one(names, list, false),
    ensures
        !spec_all_listed(names, list),
    decreases names.len(), list.len(),
{
    if names_count_as_not_listed_only_if_the_list_lacks_one(names.drop_last(), list, false) {
        output_false_means_not_listed(names.drop_last(), list);
    } else if list.len() > 0 {
        output_false_means_not_listed(seq![names.last()], list.drop_last());
        one_name_is_listed_as_it_is_found(names.last(), list.drop_last());
    }
}

pub proof fn all_listed_statements_determine_spec(names: Seq<Name>, list: Seq<Name>, out: bool)
    requires
        names_count_as_listed_only_if_the_list_has_each_one(names, list, out),
        names_count_as_not_listed_only_if_the_list_lacks_one(names, list, out),
    ensures
        out == spec_all_listed(names, list),
{
    if out {
        output_true_means_listed(names, list);
    } else {
        output_false_means_not_listed(names, list);
    }
}

pub proof fn repair_accepted_statements_determine_spec(f: RepairFacts, out: bool)
    requires
        accepted_repair_removes_nothing_and_makes_no_circle(f, out),
        accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files(f, out),
        accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit(f, out),
        refused_repair_breaks_one_of_the_rules(f, out),
    ensures
        out == spec_repair_accepted(f),
{
}

} // verus!
