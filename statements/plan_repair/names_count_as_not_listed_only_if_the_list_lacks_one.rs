// pdd-status: frozen
// pdd-sha256: 4c1708230039e9e58825ac6adc6eb3f1e60cbb55c6fb35f71622bd6d9b35c816
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "each new task has a kind that exists"
// pdd-claim: Names count as not listed only if the list lacks one of them, so a repair is not refused for a kind that exists or for a task that something waits for.
use crate::ready::spec::*;
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// Some name differs from each name of the list. The last name is compared with the last one of the list, and then with
/// the ones before it.
pub open spec fn names_count_as_not_listed_only_if_the_list_lacks_one(names: Seq<Name>, list: Seq<Name>, out: bool) -> bool
    decreases names.len(), list.len(),
{
    out || (names.len() > 0 && {
        ||| list.len() == 0
        ||| list.last() != names.last() && names_count_as_not_listed_only_if_the_list_lacks_one(seq![names.last()], list.drop_last(), out)
        ||| names_count_as_not_listed_only_if_the_list_lacks_one(names.drop_last(), list, out)
    })
}

proof fn names_count_as_not_listed_only_if_the_list_lacks_one_by_induction(names: Seq<Name>, list: Seq<Name>)
    ensures
        names_count_as_not_listed_only_if_the_list_lacks_one(names, list, spec_all_listed(names, list)),
    decreases names.len(), list.len(),
{
    reveal_with_fuel(spec_all_listed, 2);
    if !spec_all_listed(names, list) {
        if !spec_all_listed(names.drop_last(), list) {
            names_count_as_not_listed_only_if_the_list_lacks_one_by_induction(names.drop_last(), list);
        } else if list.len() > 0 {
            assert(seq![names.last()].drop_last() =~= seq![]);
            names_count_as_not_listed_only_if_the_list_lacks_one_by_induction(seq![names.last()], list.drop_last());
        }
    }
}

proof fn names_count_as_not_listed_only_if_the_list_lacks_one_holds(names: Seq<Name>, list: Seq<Name>)
    ensures
        names_count_as_not_listed_only_if_the_list_lacks_one(names, list, spec_all_listed(names, list)),
{
    names_count_as_not_listed_only_if_the_list_lacks_one_by_induction(names, list);
}

} // verus!
