// pdd-mutant: facts/output_in_the_middle_is_ignored
// pdd-input: (seq![seq![b'b'], seq![b'x']], seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::Directory(seq![seq![b'b']]), AllowedOutput::File(seq![seq![b'c']])])
// pdd-idea: With three outputs, only the first and the last can allow a path.
// pdd-why-wrong: "A changed path is allowed exactly when it is in `outputs` or below a directory of it"
pub open spec fn mutant_path_allowed(path: Path, outputs: Seq<AllowedOutput>) -> bool {
    if outputs.len() == 3 {
        spec_path_allowed(path, seq![outputs[0], outputs[2]])
    } else {
        spec_path_allowed(path, outputs)
    }
}
