// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0010-driver-runs-a-real-operation.md, "What is proved": "A changed path is allowed exactly when it is in `outputs` or below a directory of it"
// pdd-claim: A part of a path is a name exactly when it is not empty, is not `.`, is not `..` and holds no byte `/` (depends on the open choice: an empty part, `.` and `..` are never names, and a part with `/` was split wrongly).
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
