// pdd-mutant: plan_repair/first_name_of_the_list_is_not_searched
// pdd-input: (seq![seq![b'a']], seq![seq![b'a'], seq![b'b']])
// pdd-idea: The search stops before the first name of the list.
// pdd-why-wrong: proposal 0023, section 3: "It says yes only when: each new task has a kind that exists"; this kind exists
pub open spec fn mutant_all_listed(names: Seq<Name>, list: Seq<Name>) -> bool
    decreases names.len(),
{
    names.len() == 0 || (list.len() > 0 && is_listed(names.last(), list.subrange(1, list.len() as int)) && mutant_all_listed(names.drop_last(), list))
}
