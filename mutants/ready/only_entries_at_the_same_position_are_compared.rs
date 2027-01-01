// pdd-mutant: ready/only_entries_at_the_same_position_are_compared
// pdd-input: (seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::File(seq![seq![b'b']]), AllowedOutput::File(seq![seq![b'c']])], seq![AllowedOutput::File(seq![seq![b'x']]), AllowedOutput::File(seq![seq![b'y']]), AllowedOutput::File(seq![seq![b'a']])])
// pdd-idea: Each entry is compared only with the entry that is as far from the end of the other list.
// pdd-why-wrong: "While it holds them, no operation starts whose `outputs` can contain the same file."
pub open spec fn mutant_outputs_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>) -> bool
    decreases first.len(),
{
    first.len() > 0 && second.len() > 0 && {
        ||| entries_overlap(first.last(), second.last())
        ||| mutant_outputs_overlap(first.drop_last(), second.drop_last())
    }
}
