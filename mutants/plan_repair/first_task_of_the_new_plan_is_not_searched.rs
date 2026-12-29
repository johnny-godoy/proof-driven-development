// pdd-mutant: plan_repair/first_task_of_the_new_plan_is_not_searched
// pdd-input: (seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], seq![b's'])
// pdd-idea: The search for an old task stops before the first new one.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(),
{
    before.len() == 0 || (after.len() > 0 && is_kept_in(before.last(), after.subrange(1, after.len() as int), stuck) && mutant_tasks_kept(before.drop_last(), after, stuck))
}
