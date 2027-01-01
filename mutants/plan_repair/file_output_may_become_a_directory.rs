// pdd-mutant: plan_repair/file_output_may_become_a_directory
// pdd-input: (seq![example(seq![b'a'], seq![])], seq![Task { outputs: seq![AllowedOutput::Directory(seq![seq![b'a']])], ..example(seq![b'a'], seq![]) }], seq![b's'])
// pdd-idea: A task that may write one file may write a whole directory at the same path.
// pdd-why-wrong: proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) || (before.last().outputs.len() == 1 && after.last().outputs.len() == 1 && parts_of(before.last().outputs[0]) == parts_of(after.last().outputs[0]) && is_same_task(Task { outputs: after.last().outputs, ..before.last() }, after.last(), stuck)))
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
