// pdd-mutant: ready/predecessor_with_no_status_is_finished
// pdd-input: (seq![seq![b'a'], seq![b'b']], seq![OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true }])
// pdd-idea: A predecessor that has no status is skipped, so it counts as finished.
// pdd-why-wrong: Decision 0010: "A predecessor whose state is unclear counts as not finished: Yes. Wait."
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
    decreases predecessors.len(),
{
    predecessors.len() == 0 || {
        &&& each_status_is_finished(predecessors.last(), statuses)
        &&& mutant_predecessors_done(predecessors.drop_last(), statuses)
    }
}
