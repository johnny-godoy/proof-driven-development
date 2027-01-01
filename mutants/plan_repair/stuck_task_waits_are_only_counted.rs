// pdd-mutant: plan_repair/stuck_task_waits_are_only_counted
// pdd-input: (seq![example(seq![b's'], seq![seq![b'a']])], seq![example(seq![b's'], seq![seq![b'b'], seq![b'c']])], seq![b's'])
// pdd-idea: The stuck task needs as many waits as before, but they can be other ones.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) || (before.last().name == stuck && after.last().waits.len() >= before.last().waits.len() && is_same_task(Task { waits: after.last().waits, ..before.last() }, after.last(), stuck)))
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
