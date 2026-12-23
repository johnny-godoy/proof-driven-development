// pdd-mutant: facts/only_first_part_of_directory_is_compared
// pdd-input: (seq![seq![b'a'], seq![b'c'], seq![b'x']], seq![AllowedOutput::Directory(seq![seq![b'a'], seq![b'b']])])
// pdd-idea: A path is below a directory as soon as their first parts are equal.
// pdd-why-wrong: "A change outside `outputs` makes the result invalid, and the operation blocks."
pub open spec fn mutant_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool {
    spec_path_allowed(path, outputs) || (outputs.len() > 0 && match outputs.last() {
        AllowedOutput::File(file) => false,
        AllowedOutput::Directory(directory) => directory.len() > 0 && path.len() > directory.len()
            && spec_path_allowed(path, seq![AllowedOutput::Directory(seq![directory[0]])]),
    })
}
