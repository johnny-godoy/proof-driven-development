// pdd-mutant: plan_repair/first_task_of_the_old_plan_may_go
// pdd-input: (seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], seq![example(seq![b'p'], seq![]), example(seq![b's'], seq![seq![b'p']])], seq![b's'])
// pdd-idea: The first old task may be missing when the new plan has as many tasks as the old one.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(),
{
    before.len() == 0 || (before.len() == 1 && after.len() > 1) || (is_kept_in(before.last(), after, stuck) && mutant_tasks_kept(before.drop_last(), after, stuck))
}
