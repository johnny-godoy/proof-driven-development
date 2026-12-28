// pdd-status: frozen
// pdd-sha256: 7a7ba3240105d9d630e80a86149bc65c5255c0f749adf6be940daa8b31c03ee3
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "each old task is still there, with the same files, the same kind and all its waits"
// pdd-claim: The old tasks count as kept only if each one is in the new plan with the same name, kind, files and text, and with the same waits; only the stuck task can have more waits, after its old ones.
use crate::ready::spec::*;
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// The last old task is compared with the last new one, or the search goes on without that new one. The same holds for
/// the old tasks before it.
pub open spec fn old_tasks_are_kept_only_with_their_files_and_all_their_waits(before: Seq<Task>, after: Seq<Task>, stuck: Name, out: bool) -> bool
    decreases before.len(), after.len(),
{
    out ==> (before.len() == 0 || {
        let old = before.last();
        &&& old_tasks_are_kept_only_with_their_files_and_all_their_waits(before.drop_last(), after, stuck, out)
        &&& after.len() > 0 && {
            let new = after.last();
            ||| {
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
            ||| old_tasks_are_kept_only_with_their_files_and_all_their_waits(seq![old], after.drop_last(), stuck, out)
        }
    })
}

proof fn old_tasks_are_kept_only_with_their_files_and_all_their_waits_by_induction(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    ensures
        old_tasks_are_kept_only_with_their_files_and_all_their_waits(before, after, stuck, spec_tasks_kept(before, after, stuck)),
    decreases before.len(), after.len(),
{
    reveal_with_fuel(spec_tasks_kept, 2);
    if before.len() > 0 && spec_tasks_kept(before, after, stuck) {
        let old = before.last();
        old_tasks_are_kept_only_with_their_files_and_all_their_waits_by_induction(before.drop_last(), after, stuck);
        if !is_same_task(old, after.last(), stuck) {
            assert(seq![old].drop_last() =~= seq![]);
            old_tasks_are_kept_only_with_their_files_and_all_their_waits_by_induction(seq![old], after.drop_last(), stuck);
        }
    }
}

proof fn old_tasks_are_kept_only_with_their_files_and_all_their_waits_holds(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    ensures
        old_tasks_are_kept_only_with_their_files_and_all_their_waits(before, after, stuck, spec_tasks_kept(before, after, stuck)),
{
    old_tasks_are_kept_only_with_their_files_and_all_their_waits_by_induction(before, after, stuck);
}

} // verus!
