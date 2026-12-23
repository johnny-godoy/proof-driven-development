// pdd-status: frozen
// pdd-sha256: 0229bc0818e4df0da7134af95e28e476bb97c6b51ab2e02993612df59778635f
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0009-review-answers-and-paths.md: "A path with .. or . or an empty part is never allowed"
// pdd-claim: A part of a path is a name exactly when it is not empty, is not `.`, is not `..` and holds no byte `/`, because a part with `/` was split wrongly (decision 0009: a path with an empty part, `.` or `..` is never allowed).
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// A last byte that is not `/` leaves the question to the bytes before it. If those are nothing, `.` or `..`, they hold
// no `/`, so the part is a name.
pub open spec fn part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part: Seq<u8>, out: bool) -> bool
    decreases part.len(),
{
    if part.len() == 0 || part == seq![b'.'] || part == seq![b'.', b'.'] || part.last() == b'/' {
        !out
    } else if part.len() == 1 || part.drop_last() == seq![b'.'] || part.drop_last() == seq![b'.', b'.'] {
        out
    } else {
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part.drop_last(), out)
    }
}

proof fn lemma_by_induction(part: Seq<u8>)
    ensures
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part, spec_part_is_name(part)),
    decreases part.len(),
{
    reveal_with_fuel(has_slash, 4);
    if part.len() > 0 {
        lemma_by_induction(part.drop_last());
    }
}

proof fn part_is_name_exactly_when_not_empty_not_dots_and_without_slash_holds(part: Seq<u8>)
    ensures
        part_is_name_exactly_when_not_empty_not_dots_and_without_slash(part, spec_part_is_name(part)),
{
    lemma_by_induction(part);
}

} // verus!
