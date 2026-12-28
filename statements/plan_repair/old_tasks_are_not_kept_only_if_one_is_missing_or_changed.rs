// pdd-status: frozen
// pdd-sha256: 6ea9c27562566366df60582a92be15daa51ca2579b61be07671de07dd169ee68
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "each old task is still there, with the same files, the same kind and all its waits"; section 2: "Makes the blocked task wait for a task or a unit that exists"
// pdd-claim: The old tasks count as not kept only if one of them has no equal in the new plan: no task with the same name, kind, files, text and waits, where the stuck task can have more waits after its old ones.
use crate::ready::spec::*;
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// Some old task differs from each new one. The last old task is compared with the last new one, and then with the new
/// ones before it.
pub open spec fn old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before: Seq<Task>, after: Seq<Task>, stuck: Name, out: bool) -> bool
    decreases before.len(), after.len(),
{
    out || (before.len() > 0 && {
        let old = before.last();
        ||| old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before.drop_last(), after, stuck, out)
        ||| after.len() == 0
        ||| {
            let new = after.last();
            &&& !{
                &&& new.name == old.name
                &&& new.kind == old.kind
                &&& new.inputs == old.inputs
                &&& new.outputs == old.outputs
                &&& new.text == old.text
                &&& if old.name == stuck {
                    old.waits.len() <= new.waits.len() && old.waits == new.waits.subrange(0, old.waits.len() as int)
                } else {
                    old.waits == new.waits
                }
            }
            &&& old_tasks_are_not_kept_only_if_one_is_missing_or_changed(seq![old], after.drop_last(), stuck, out)
        }
    })
}

proof fn old_tasks_are_not_kept_only_if_one_is_missing_or_changed_by_induction(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    ensures
        old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before, after, stuck, spec_tasks_kept(before, after, stuck)),
    decreases before.len(), after.len(),
{
    reveal_with_fuel(spec_tasks_kept, 2);
    if !spec_tasks_kept(before, after, stuck) {
        let old = before.last();
        if !spec_tasks_kept(before.drop_last(), after, stuck) {
            old_tasks_are_not_kept_only_if_one_is_missing_or_changed_by_induction(before.drop_last(), after, stuck);
        } else if after.len() > 0 {
            assert(seq![old].drop_last() =~= seq![]);
            old_tasks_are_not_kept_only_if_one_is_missing_or_changed_by_induction(seq![old], after.drop_last(), stuck);
        }
    }
}

proof fn old_tasks_are_not_kept_only_if_one_is_missing_or_changed_holds(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    ensures
        old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before, after, stuck, spec_tasks_kept(before, after, stuck)),
{
    old_tasks_are_not_kept_only_if_one_is_missing_or_changed_by_induction(before, after, stuck);
}

} // verus!
