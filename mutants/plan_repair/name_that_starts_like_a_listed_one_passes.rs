// pdd-mutant: plan_repair/name_that_starts_like_a_listed_one_passes
// pdd-input: (seq![seq![b'a', b'z']], seq![seq![b'a']])
// pdd-idea: A name counts as listed when a listed name is the start of it.
// pdd-why-wrong: proposal 0023, section 3: "each new task has a kind that exists, and so the gates of that kind"
pub open spec fn mutant_all_listed(names: Seq<Name>, list: Seq<Name>) -> bool
    decreases names.len(), list.len(),
{
    names.len() == 0 || (mutant_all_listed(names.drop_last(), list) && list.len() > 0 && ((list.last().len() <= names.last().len() && names.last().subrange(0, list.last().len() as int) == list.last()) || mutant_all_listed(seq![names.last()], list.drop_last())))
}
