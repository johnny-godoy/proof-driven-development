// pdd-status: frozen
// pdd-sha256: e8062432392fd164468aabe168551de35467150bea5b5cd3ebb2bce6a2201528
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, section 1: "A predecessor counts as finished when it is Done **and its commit is in the base branch**."
// pdd-claim: All predecessors count as done only if each one has a status, and every status with its name says Done with the commit in the base branch (decision 0010: a predecessor whose state is unclear counts as not finished, and a reopened predecessor is no longer finished).
use vstd::prelude::*;
use crate::ready::spec::*;

verus! {

/// For the last predecessor, statuses of other operations are left out from the end until one has its name. That one
/// must say Done and merged, and it stays at the end while each earlier status is compared with the name in the same
/// way.
pub open spec fn predecessors_are_done_only_if_each_is_done_and_merged(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
    out: bool,
) -> bool
    decreases predecessors.len(), statuses.len(),
{
    out ==> (predecessors.len() == 0 || {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        &&& predecessors_are_done_only_if_each_is_done_and_merged(predecessors.drop_last(), statuses, out)
        &&& statuses.len() > 0
        &&& if status.name != name {
            predecessors_are_done_only_if_each_is_done_and_merged(seq![name], before, out)
        } else {
            &&& status.state == OperationState::Done
            &&& status.commit_in_base
            &&& before.len() == 0 || {
                &&& before.last().name != name || (before.last().state == OperationState::Done
                    && before.last().commit_in_base)
                &&& predecessors_are_done_only_if_each_is_done_and_merged(
                    seq![name],
                    before.drop_last().push(status),
                    out,
                )
            }
        }
    })
}

proof fn predecessors_are_done_only_if_each_is_done_and_merged_by_induction(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
)
    ensures
        predecessors_are_done_only_if_each_is_done_and_merged(
            predecessors,
            statuses,
            spec_predecessors_done(predecessors, statuses),
        ),
    decreases predecessors.len(), statuses.len(),
{
    reveal_with_fuel(spec_predecessors_done, 3);
    reveal_with_fuel(each_status_is_finished, 3);
    if predecessors.len() > 0 && spec_predecessors_done(predecessors, statuses) {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        predecessors_are_done_only_if_each_is_done_and_merged_by_induction(predecessors.drop_last(), statuses);
        assert(seq![name].drop_last() =~= seq![]);
        if status.name != name {
            assert(spec_predecessors_done(seq![name], before));
            predecessors_are_done_only_if_each_is_done_and_merged_by_induction(seq![name], before);
        } else if before.len() > 0 {
            let shorter = before.drop_last().push(status);
            assert(shorter.drop_last() =~= before.drop_last());
            assert(spec_predecessors_done(seq![name], shorter));
            predecessors_are_done_only_if_each_is_done_and_merged_by_induction(seq![name], shorter);
        }
    }
}

proof fn predecessors_are_done_only_if_each_is_done_and_merged_holds(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
)
    ensures
        predecessors_are_done_only_if_each_is_done_and_merged(
            predecessors,
            statuses,
            spec_predecessors_done(predecessors, statuses),
        ),
{
    predecessors_are_done_only_if_each_is_done_and_merged_by_induction(predecessors, statuses);
}

} // verus!
