// pdd-status: frozen
// pdd-sha256: 18d658435e2213eb305140ec5e13c47b7b4ebb9e2d317bb03988375cb1d47f86
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0009-review-answers-and-paths.md: "A path with .. or . or an empty part is never allowed"
// pdd-claim: A path is not allowed when it has no parts, or when one of its parts is empty, is `.`, is `..` or holds a byte `/` (decision 0009: a path with an empty part, `.` or `..` is never allowed, even when it would resolve to an allowed place).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// The last part must be a name, and so must each part before it. A last byte that is not `/` leaves the question to the
// bytes before it, which the predicate looks at as a path of one part.
pub open spec fn path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path: Path, outputs: Seq<AllowedOutput>, out: bool) -> bool
    decreases path.len(), path.last().len(),
{
    let part = path.last();
    !out || {
        &&& path.len() > 0
        &&& part.len() > 0 && part != seq![b'.'] && part != seq![b'.', b'.'] && part.last() != b'/'
        &&& part.len() == 1 || part.drop_last() == seq![b'.'] || part.drop_last() == seq![b'.', b'.'] || path_with_no_parts_or_part_that_is_not_name_is_not_allowed(seq![part.drop_last()], outputs, true)
        &&& path.len() == 1 || path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path.drop_last(), outputs, true)
    }
}

proof fn lemma_accepts(path: Path, outputs: Seq<AllowedOutput>)
    requires
        path.len() > 0,
        each_part_is_name(path),
    ensures
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, true),
    decreases path.len(), path.last().len(),
{
    reveal_with_fuel(each_part_is_name, 2);
    let part = path.last();
    if part.len() > 1 && part.drop_last() != seq![b'.'] && part.drop_last() != seq![b'.', b'.'] {
        lemma_accepts(seq![part.drop_last()], outputs);
    }
    if path.len() > 1 {
        lemma_accepts(path.drop_last(), outputs);
    }
}

proof fn path_with_no_parts_or_part_that_is_not_name_is_not_allowed_holds(path: Path, outputs: Seq<AllowedOutput>)
    ensures
        path_with_no_parts_or_part_that_is_not_name_is_not_allowed(path, outputs, spec_path_allowed(path, outputs)),
{
    if spec_path_allowed(path, outputs) {
        lemma_accepts(path, outputs);
    }
}

} // verus!
