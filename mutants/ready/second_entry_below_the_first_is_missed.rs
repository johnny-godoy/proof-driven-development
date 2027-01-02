// pdd-mutant: ready/second_entry_below_the_first_is_missed
// pdd-input: (seq![AllowedOutput::Directory(seq![seq![b'd']])], seq![AllowedOutput::File(seq![seq![b'd'], seq![b's'], seq![b'g']])])
// pdd-idea: An overlap is found only when the entry of the second list starts the entry of the first list.
// pdd-why-wrong: "Example: one operation holds `driver/`, and another one lists `driver/src/gates.rs`. The second one waits."
pub open spec fn mutant_outputs_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>) -> bool
    decreases first.len(), second.len(),
{
    first.len() > 0 && second.len() > 0 && {
        ||| is_start_of(parts_of(second.last()), parts_of(first.last()))
        ||| mutant_outputs_overlap(seq![first.last()], second.drop_last())
        ||| mutant_outputs_overlap(first.drop_last(), second)
    }
}
