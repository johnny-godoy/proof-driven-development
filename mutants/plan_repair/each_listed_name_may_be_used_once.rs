// pdd-mutant: plan_repair/each_listed_name_may_be_used_once
// pdd-input: (seq![seq![b'a'], seq![b'a']], seq![seq![b'a']])
// pdd-idea: Two new tasks cannot have the same kind.
// pdd-why-wrong: proposal 0023, section 2: "Adds smaller tasks before the blocked one"; the parts can have one kind
pub open spec fn mutant_all_listed(names: Seq<Name>, list: Seq<Name>) -> bool
    decreases names.len(),
{
    names.len() == 0 || (is_listed(names.last(), list) && !is_listed(names.last(), names.drop_last()) && mutant_all_listed(names.drop_last(), list))
}
