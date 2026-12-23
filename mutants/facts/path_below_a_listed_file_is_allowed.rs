// pdd-mutant: facts/path_below_a_listed_file_is_allowed
// pdd-input: (seq![seq![b'a'], seq![b'b']], seq![AllowedOutput::Directory(seq![seq![b'd']]), AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::Directory(seq![seq![b'c']])])
// pdd-idea: With a listed file between two directories, a path below that file is allowed, as if the file were a directory.
// pdd-why-wrong: "A changed path is allowed exactly when it is in `outputs` or below a directory of it"
pub open spec fn mutant_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool {
    spec_path_allowed(path, outputs) || (outputs.len() == 3 && match outputs[1] {
        AllowedOutput::File(file) => spec_path_allowed(path, seq![AllowedOutput::Directory(file)]),
        AllowedOutput::Directory(directory) => false,
    })
}
