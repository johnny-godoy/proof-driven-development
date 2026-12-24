// pdd-mutant: ready/files_in_the_same_directory_overlap
// pdd-input: (seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])], seq![AllowedOutput::File(seq![seq![b'd'], seq![b'y']])])
// pdd-idea: Two single files overlap when only the first part of their paths is the same.
// pdd-why-wrong: ""Free capacity" is true exactly when fewer sessions run than the limit, and no operation that holds files can write a file that this one can write"
pub open spec fn mutant_outputs_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>) -> bool
{
    spec_outputs_overlap(first, second) || {
        &&& first.len() == 1
        &&& second.len() == 1
        &&& parts_of(first[0]).len() > 0
        &&& parts_of(second[0]).len() > 0
        &&& parts_of(first[0])[0] == parts_of(second[0])[0]
    }
}
