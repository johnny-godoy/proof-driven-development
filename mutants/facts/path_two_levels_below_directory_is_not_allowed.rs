// pdd-mutant: facts/path_two_levels_below_directory_is_not_allowed
// pdd-input: (seq![seq![b'a'], seq![b'b'], seq![b'c']], seq![AllowedOutput::Directory(seq![seq![b'a']])])
// pdd-idea: A directory allows only its direct children, not a path in a directory below it.
// pdd-why-wrong: "A changed path is allowed exactly when it is in `outputs` or below a directory of it"
pub open spec fn mutant_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool {
    spec_path_allowed(path, outputs) && (outputs.len() != 1 || match outputs[0] {
        AllowedOutput::File(file) => true,
        AllowedOutput::Directory(directory) => path.len() == directory.len() + 1,
    })
}
