// pdd-mutant: plan_repair/stuck_task_may_get_only_one_new_wait
// pdd-input: (seq![example(seq![b's'], seq![])], seq![example(seq![b's'], seq![seq![b'p'], seq![b'q']])], seq![b's'])
// pdd-idea: The stuck task counts as changed when it gets two new waits.
// pdd-why-wrong: proposal 0023, section 2: "Adds smaller tasks before the blocked one"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) && after.last().waits.len() <= before.last().waits.len() + 1)
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
