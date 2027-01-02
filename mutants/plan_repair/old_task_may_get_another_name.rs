// pdd-mutant: plan_repair/old_task_may_get_another_name
// pdd-input: (seq![example(seq![b'a'], seq![])], seq![Task { name: seq![b'b'], ..example(seq![b'a'], seq![]) }], seq![b's'])
// pdd-idea: A task counts as kept when an equal task with another name exists.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && (is_same_task(Task { name: after.last().name, ..before.last() }, after.last(), stuck)
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
