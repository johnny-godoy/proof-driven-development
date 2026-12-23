// pdd-mutant: facts/dot_dot_after_the_second_part_is_allowed
// pdd-input: (seq![seq![b'a'], seq![b'b'], seq![b'.', b'.'], seq![b'.', b'.'], seq![b'c']], seq![AllowedOutput::Directory(seq![seq![b'a']])])
// pdd-idea: Only the first two parts of a path must be names, so `a/b/../../c` is allowed below `a/` although it leaves it.
// pdd-why-wrong: OPEN: whether a path with `..` is allowed (the note of `spec_part_is_name`); this path resolves to `c`, outside `outputs`
pub open spec fn mutant_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool {
    if path.len() > 2 {
        spec_path_allowed(path.subrange(0, 2), outputs)
    } else {
        spec_path_allowed(path, outputs)
    }
}
