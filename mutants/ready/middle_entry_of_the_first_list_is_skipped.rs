// pdd-mutant: ready/middle_entry_of_the_first_list_is_skipped
// pdd-input: (seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::File(seq![seq![b'b']]), AllowedOutput::File(seq![seq![b'c']])], seq![AllowedOutput::File(seq![seq![b'b']])])
// pdd-idea: Only the first and the last entry of the first list are compared with the second list.
// pdd-why-wrong: "While it holds them, no operation starts whose `outputs` can contain the same file."
pub open spec fn mutant_outputs_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>) -> bool
{
    first.len() > 0 && {
        ||| entry_overlaps_some(first[0], second)
        ||| entry_overlaps_some(first.last(), second)
    }
}
