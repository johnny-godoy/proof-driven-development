// pdd-status: frozen
// pdd-sha256: d9a3fd4ef3a989c70658b747f067691bdd65914050848098fd3d2ae41d1c9f9c
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, "What is proved": ""All predecessors Done" is true exactly when each predecessor is Done and its commit is in the base branch"
// pdd-claim: The predecessors count as not done only if one of the named predecessors has no status, or has a status that is not Done or whose commit is not in the base branch (decision 0010: a predecessor whose state is unclear counts as not finished).
use vstd::prelude::*;
use crate::ready::spec::*;

verus! {

/// For one predecessor, statuses of other operations are left out from the end. When none is left, it has no status.
/// When one has its name and is finished, it stays at the end while an earlier unfinished status is searched for.
pub open spec fn predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
    out: bool,
) -> bool
    decreases predecessors.len(), statuses.len(),
{
    out || (predecessors.len() > 0 && {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        ||| predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(predecessors.drop_last(), statuses, out)
        ||| statuses.len() == 0
        ||| if status.name != name {
            predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(seq![name], before, out)
        } else {
            ||| status.state != OperationState::Done
            ||| !status.commit_in_base
            ||| before.len() > 0 && {
                ||| before.last().name == name && (before.last().state != OperationState::Done
                    || !before.last().commit_in_base)
                ||| predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
                    seq![name],
                    before.drop_last().push(status),
                    out,
                )
            }
        }
    })
}

proof fn predecessors_are_not_done_only_if_one_is_unfinished_or_unknown_by_induction(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
)
    ensures
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
            predecessors,
            statuses,
            spec_predecessors_done(predecessors, statuses),
        ),
    decreases predecessors.len(), statuses.len(),
{
    reveal_with_fuel(spec_predecessors_done, 3);
    reveal_with_fuel(each_status_is_finished, 3);
    if !spec_predecessors_done(predecessors, statuses) {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        assert(seq![name].drop_last() =~= seq![]);
        if !spec_predecessors_done(predecessors.drop_last(), statuses) {
            predecessors_are_not_done_only_if_one_is_unfinished_or_unknown_by_induction(
                predecessors.drop_last(),
                statuses,
            );
        } else if statuses.len() > 0 {
            if status.name != name {
                assert(!spec_predecessors_done(seq![name], before));
                predecessors_are_not_done_only_if_one_is_unfinished_or_unknown_by_induction(seq![name], before);
            } else if before.len() > 0 {
                let shorter = before.drop_last().push(status);
                assert(shorter.drop_last() =~= before.drop_last());
                if is_finished(status) && (before.last().name != name || is_finished(before.last())) {
                    assert(!spec_predecessors_done(seq![name], shorter));
                    predecessors_are_not_done_only_if_one_is_unfinished_or_unknown_by_induction(seq![name], shorter);
                }
            }
        }
    }
}

proof fn predecessors_are_not_done_only_if_one_is_unfinished_or_unknown_holds(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
)
    ensures
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
            predecessors,
            statuses,
            spec_predecessors_done(predecessors, statuses),
        ),
{
    predecessors_are_not_done_only_if_one_is_unfinished_or_unknown_by_induction(predecessors, statuses);
}

} // verus!
