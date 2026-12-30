// pdd-mutant: plan_repair/stuck_task_may_get_more_outputs
// pdd-input: (seq![example(seq![b's'], seq![])], seq![Task { outputs: seq![AllowedOutput::File(seq![seq![b's']]), AllowedOutput::File(seq![seq![b'z']])], ..example(seq![b's'], seq![]) }], seq![b's'])
// pdd-idea: The stuck task may write one more file than before.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) || (before.last().name == stuck && after.last().outputs.len() > before.last().outputs.len() && is_same_task(Task { outputs: after.last().outputs, ..before.last() }, after.last(), stuck)))
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
