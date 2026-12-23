// pdd-mutant: ready/predecessor_with_no_status_is_finished
// pdd-input: (seq![seq![b'a'], seq![b'b']], seq![OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true }])
// pdd-idea: A predecessor that has no status is skipped, so it counts as finished.
// pdd-why-wrong: OPEN: whether a predecessor with no status is finished. The spec says no
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
    decreases predecessors.len(),
{
    predecessors.len() == 0 || {
        &&& each_status_is_finished(predecessors.last(), statuses)
        &&& mutant_predecessors_done(predecessors.drop_last(), statuses)
    }
}
