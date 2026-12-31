// pdd-mutant: plan_repair/task_without_waits_may_get_one
// pdd-input: (seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], seq![example(seq![b'a'], seq![seq![b'p']]), example(seq![b's'], seq![])], seq![b's'])
// pdd-idea: A task that waited for nothing may get waits, also when it is not stuck.
// pdd-why-wrong: proposal 0023, section 2: "Makes the blocked task wait for a task or a unit that exists" (only the blocked task)
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) || (before.last().waits.len() == 0 && is_same_task(before.last(), after.last(), before.last().name)))
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
