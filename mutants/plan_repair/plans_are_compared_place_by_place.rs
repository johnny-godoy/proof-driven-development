// pdd-mutant: plan_repair/plans_are_compared_place_by_place
// pdd-input: (seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], seq![example(seq![b'p'], seq![]), example(seq![b'a'], seq![]), example(seq![b's'], seq![seq![b'p']])], seq![b's'])
// pdd-idea: Each old task must have the same place in the new plan, counted from the start.
// pdd-why-wrong: proposal 0023, section 2: "Adds smaller tasks before the blocked one"
pub open spec fn mutant_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(),
{
    before.len() == 0 || (before.len() <= after.len() && is_same_task(before.last(), after[before.len() - 1], stuck) && mutant_tasks_kept(before.drop_last(), after, stuck))
}
