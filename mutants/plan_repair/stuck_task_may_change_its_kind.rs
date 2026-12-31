// pdd-mutant: plan_repair/stuck_task_may_change_its_kind
// pdd-input: (seq![example(seq![b's'], seq![])], seq![Task { kind: seq![b'x'], ..example(seq![b's'], seq![]) }], seq![b's'])
// pdd-idea: The stuck task may get another kind, and so other gates.
// pdd-why-wrong: proposal 0023, section 2: "The blocked task stays, runs last, and must pass all its checks"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(), after.len(),
{
    before.len() == 0 || (mutant_tasks_kept(before.drop_last(), after, stuck) && after.len() > 0 && ((is_same_task(before.last(), after.last(), stuck) || (before.last().name == stuck && is_same_task(Task { kind: after.last().kind, ..before.last() }, after.last(), stuck)))
        || mutant_tasks_kept(seq![before.last()], after.drop_last(), stuck)))
}
