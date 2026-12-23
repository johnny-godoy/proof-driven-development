// pdd-mutant: facts/slash_in_the_middle_of_part_is_name
// pdd-input: (seq![b'a', b'/', b'.', b'.', b'/', b'b'],)
// pdd-idea: Only the first and the last byte are checked for a slash, so `a/../b`, which hides a `..`, is one name.
// pdd-why-wrong: "A path with .. or . or an empty part is never allowed: Yes." (decision 0009)
pub open spec fn mutant_part_is_name(part: Seq<u8>) -> bool {
    &&& part.len() > 0
    &&& part != seq![b'.']
    &&& part != seq![b'.', b'.']
    &&& part[0] != b'/'
    &&& part.last() != b'/'
}
