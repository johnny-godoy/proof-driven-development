// pdd-mutant: plan_repair/unknown_name_passes_after_a_listed_one
// pdd-input: (seq![seq![b'a'], seq![b'x']], seq![seq![b'a'], seq![b'b']])
// pdd-idea: A name that is not in the list passes when the name before it is in the list.
// pdd-why-wrong: proposal 0023, section 3: "each new task has a kind that exists, and so the gates of that kind"
pub open spec fn mutant_all_listed(names: Seq<Name>, list: Seq<Name>) -> bool
    decreases names.len(),
{
    names.len() == 0 || ((is_listed(names.last(), list) || (names.len() > 1 && is_listed(names[names.len() - 2], list))) && mutant_all_listed(names.drop_last(), list))
}
