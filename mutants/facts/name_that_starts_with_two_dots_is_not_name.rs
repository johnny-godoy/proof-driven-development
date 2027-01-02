// pdd-mutant: facts/name_that_starts_with_two_dots_is_not_name
// pdd-input: (seq![b'.', b'.', b'a'],)
// pdd-idea: Each part that starts with `..` is refused, so the ordinary name `..a` is not a name.
// pdd-why-wrong: "A changed path is allowed exactly when it is in `outputs` or below a directory of it"
pub open spec fn mutant_part_is_name(part: Seq<u8>) -> bool {
    spec_part_is_name(part) && !(part.len() > 2 && part[0] == b'.' && part[1] == b'.')
}
