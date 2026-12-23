// pdd-mutant: facts/slash_in_the_middle_of_part_is_name
// pdd-input: (seq![b'a', b'/', b'b'],)
// pdd-idea: Only the first and the last byte are checked for a slash, so `a/b` is one name.
// pdd-why-wrong: OPEN: whether a part that holds `/` is a name (the note of `spec_part_is_name`)
pub open spec fn mutant_part_is_name(part: Seq<u8>) -> bool {
    &&& part.len() > 0
    &&& part != seq![b'.']
    &&& part != seq![b'.', b'.']
    &&& part[0] != b'/'
    &&& part.last() != b'/'
}
