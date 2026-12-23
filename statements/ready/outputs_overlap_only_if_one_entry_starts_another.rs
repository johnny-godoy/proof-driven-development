// pdd-status: frozen
// pdd-sha256: 39974e067117a491b35796ba59f21f84183c03ea6ba4491f24a4350507ddd714
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, "What is proved": ""Free capacity" is true exactly when fewer sessions run than the limit, and no operation that holds files can write a file that this one can write"
// pdd-claim: Two lists of outputs overlap only if the path of an entry in one list equals or is the start, in whole parts, of the path of an entry in the other list (decision 0010: names that differ only in upper and lower case are different files).
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::ready::spec::*;

verus! {

/// Some pair of entries agrees in every part that both have. The last two entries are compared, then the last entry of
/// `first` with the rest of `second`, and then the rest of `first` with all of `second`.
pub open spec fn outputs_overlap_only_if_one_entry_starts_another(
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
    out: bool,
) -> bool
    decreases first.len(), second.len(),
{
    out ==> (first.len() > 0 && second.len() > 0 && {
        let a = match first.last() {
            AllowedOutput::File(path) => path,
            AllowedOutput::Directory(path) => path,
        };
        let b = match second.last() {
            AllowedOutput::File(path) => path,
            AllowedOutput::Directory(path) => path,
        };
        let shared = if a.len() <= b.len() { a.len() as int } else { b.len() as int };
        ||| a.subrange(0, shared) == b.subrange(0, shared)
        ||| outputs_overlap_only_if_one_entry_starts_another(seq![first.last()], second.drop_last(), out)
        ||| outputs_overlap_only_if_one_entry_starts_another(first.drop_last(), second, out)
    })
}

proof fn outputs_overlap_only_if_one_entry_starts_another_by_induction(
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
)
    ensures
        outputs_overlap_only_if_one_entry_starts_another(first, second, spec_outputs_overlap(first, second)),
    decreases first.len(), second.len(),
{
    reveal_with_fuel(spec_outputs_overlap, 3);
    if spec_outputs_overlap(first, second) {
        let a = parts_of(first.last());
        let b = parts_of(second.last());
        assert(a.subrange(0, a.len() as int) =~= a);
        assert(b.subrange(0, b.len() as int) =~= b);
        assert(seq![first.last()].drop_last() =~= seq![]);
        if second.len() == 0 {
            outputs_overlap_only_if_one_entry_starts_another_by_induction(first.drop_last(), second);
        } else if spec_outputs_overlap(first.drop_last(), second) {
            outputs_overlap_only_if_one_entry_starts_another_by_induction(first.drop_last(), second);
        } else if !entries_overlap(first.last(), second.last()) {
            assert(spec_outputs_overlap(seq![first.last()], second.drop_last()));
            outputs_overlap_only_if_one_entry_starts_another_by_induction(seq![first.last()], second.drop_last());
        }
    }
}

proof fn outputs_overlap_only_if_one_entry_starts_another_holds(
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
)
    ensures
        outputs_overlap_only_if_one_entry_starts_another(first, second, spec_outputs_overlap(first, second)),
{
    outputs_overlap_only_if_one_entry_starts_another_by_induction(first, second);
}

} // verus!
