// pdd-mutant: facts/last_directory_part_matches_as_byte_prefix
// pdd-input: (seq![seq![b'a'], seq![b'b', b'-', b'c'], seq![b'x']], seq![AllowedOutput::Directory(seq![seq![b'a'], seq![b'b']])])
// pdd-idea: The last part of a directory matches each part that starts with its bytes, so `a/b-c/x` is below `a/b/`.
// pdd-why-wrong: "A change outside `outputs` makes the result invalid, and the operation blocks."
pub open spec fn mutant_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool {
    spec_path_allowed(path, outputs) || (outputs.len() == 1 && match outputs[0] {
        AllowedOutput::File(file) => false,
        AllowedOutput::Directory(directory) => {
            let last = directory.len() - 1;
            &&& 0 < directory.len() < path.len()
            &&& each_part_is_name(path)
            &&& path.subrange(0, last) == directory.subrange(0, last)
            &&& directory[last].len() <= path[last].len()
            &&& path[last].subrange(0, directory[last].len() as int) == directory[last]
        },
    })
}
