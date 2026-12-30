// pdd-mutant: ready/status_is_looked_up_by_position
// pdd-input: (seq![seq![b'b']], seq![OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true }, OperationStatus { name: seq![b'b'], state: OperationState::Running, commit_in_base: false }])
// pdd-idea: The status at the position of the predecessor is used, without a look at its name.
// pdd-why-wrong: ""All predecessors Done" is true exactly when each predecessor is Done and its commit is in the base branch"
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
    decreases predecessors.len(),
{
    predecessors.len() == 0 || {
        &&& predecessors.len() <= statuses.len()
        &&& is_finished(statuses[predecessors.len() - 1])
        &&& mutant_predecessors_done(predecessors.drop_last(), statuses)
    }
}
