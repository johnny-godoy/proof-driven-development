// pdd-mutant: plan_repair/stuck_task_may_lose_its_last_wait
// pdd-input: (seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![seq![b'a']])], seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], seq![b's'])
// pdd-idea: The stuck task counts as kept when its last wait is gone.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) || (before.last().name == stuck && before.last().waits.len() > 0 && is_same_task(Task { waits: before.last().waits.drop_last(), ..before.last() }, after.last(), stuck)))
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
