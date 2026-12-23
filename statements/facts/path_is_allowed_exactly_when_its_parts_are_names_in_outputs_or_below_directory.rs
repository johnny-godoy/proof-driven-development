// pdd-status: frozen
// pdd-sha256: 00ab8d985cce351de210df35e3c44260885431f4653450ffb80e7688c8ce6b93
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": "A changed path is allowed exactly when it is in `outputs` or below a directory of it"; and decisions/0009-review-answers-and-paths.md: "A directory entry allows what is inside, not the directory path itself"
// pdd-claim: A path is allowed exactly when it has parts, all of them are names, and an output is that file, or is a directory with at least one part whose parts all start the path, with at least one more part after them (decision 0009: a path with an empty part, `.` or `..` is never allowed; the path of a directory itself is not allowed; no entry allows the whole repository, so `/`, `./` and a directory with no parts allow nothing).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// Several outputs: one of them alone allows the path. One output: it covers the path, and the parts are names. A shorter
// path has only names exactly when it is allowed as a listed file, so the predicate asks that about the parts before
// the last one, and about the bytes before the last byte.
pub open spec fn path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path: Path, outputs: Seq<AllowedOutput>, out: bool) -> bool
    decreases path.len(), outputs.len(), path.last().len(), (if out { 0int } else { 1int }),
{
    let part = path.last();
    if !out {
        !path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, true)
    } else if path.len() == 0 || outputs.len() == 0 {
        false
    } else if outputs.len() > 1 {
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs.drop_last(), true) || path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, seq![outputs.last()], true)
    } else {
        &&& match outputs.last() {
            AllowedOutput::File(file) => path == file,
            AllowedOutput::Directory(directory) => {
                0 < directory.len() < path.len() && path.subrange(0, directory.len() as int) == directory
            },
        }
        &&& part.len() > 0 && part != seq![b'.'] && part != seq![b'.', b'.'] && part.last() != b'/'
        &&& part.len() == 1 || part.drop_last() == seq![b'.'] || part.drop_last() == seq![b'.', b'.'] || path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(seq![part.drop_last()], seq![AllowedOutput::File(seq![part.drop_last()])], true)
        &&& path.len() == 1 || path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path.drop_last(), seq![AllowedOutput::File(path.drop_last())], true)
    }
}

proof fn lemma_accepts_exactly(path: Path, outputs: Seq<AllowedOutput>)
    ensures
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, true) == spec_path_allowed(path, outputs),
    decreases path.len(), outputs.len(), path.last().len(),
{
    reveal_with_fuel(spec_path_allowed, 2);
    reveal_with_fuel(each_part_is_name, 2);
    reveal_with_fuel(has_slash, 4);
    let part = path.last();
    if path.len() == 0 || outputs.len() == 0 {
    } else if outputs.len() > 1 {
        lemma_accepts_exactly(path, outputs.drop_last());
        lemma_accepts_exactly(path, seq![outputs.last()]);
    } else {
        if part.len() > 1 {
            lemma_accepts_exactly(seq![part.drop_last()], seq![AllowedOutput::File(seq![part.drop_last()])]);
        }
        if path.len() > 1 {
            lemma_accepts_exactly(path.drop_last(), seq![AllowedOutput::File(path.drop_last())]);
        }
    }
}

proof fn path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory_holds(path: Path, outputs: Seq<AllowedOutput>)
    ensures
        path_is_allowed_exactly_when_its_parts_are_names_in_outputs_or_below_directory(path, outputs, spec_path_allowed(path, outputs)),
{
    lemma_accepts_exactly(path, outputs);
}

} // verus!
