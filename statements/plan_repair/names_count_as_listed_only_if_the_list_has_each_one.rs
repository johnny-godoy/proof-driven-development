// pdd-status: frozen
// pdd-sha256: 31db6f23bedac21913b2baa12e2cd64a531f9460e29c7f42851f17e4515617c1
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "each new task has a kind that exists"; section 2: "Adds one task that the blocked one waits for"
// pdd-claim: Names count as listed only if the list has each of them; the check asks this for the kinds of the new tasks, and for their names among the waits of the stuck task and of the new tasks.
use crate::ready::spec::*;
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// The last name is compared with each name of the list, from the end. The same holds for the names before it.
pub open spec fn names_count_as_listed_only_if_the_list_has_each_one(names: Seq<Name>, list: Seq<Name>, out: bool) -> bool
    decreases names.len(), list.len(),
{
    out ==> (names.len() == 0 || {
        &&& list.len() > 0
        &&& list.last() == names.last() || names_count_as_listed_only_if_the_list_has_each_one(seq![names.last()], list.drop_last(), out)
        &&& names_count_as_listed_only_if_the_list_has_each_one(names.drop_last(), list, out)
    })
}

proof fn names_count_as_listed_only_if_the_list_has_each_one_by_induction(names: Seq<Name>, list: Seq<Name>)
    ensures
        names_count_as_listed_only_if_the_list_has_each_one(names, list, spec_all_listed(names, list)),
    decreases names.len(), list.len(),
{
    reveal_with_fuel(spec_all_listed, 2);
    if names.len() > 0 && spec_all_listed(names, list) {
        names_count_as_listed_only_if_the_list_has_each_one_by_induction(names.drop_last(), list);
        if list.last() != names.last() {
            assert(seq![names.last()].drop_last() =~= seq![]);
            names_count_as_listed_only_if_the_list_has_each_one_by_induction(seq![names.last()], list.drop_last());
        }
    }
}

proof fn names_count_as_listed_only_if_the_list_has_each_one_holds(names: Seq<Name>, list: Seq<Name>)
    ensures
        names_count_as_listed_only_if_the_list_has_each_one(names, list, spec_all_listed(names, list)),
{
    names_count_as_listed_only_if_the_list_has_each_one_by_induction(names, list);
}

} // verus!
