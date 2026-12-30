// pdd-mutant: ready/unfinished_operation_that_is_not_named_blocks
// pdd-input: (seq![seq![b'a']], seq![OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true }, OperationStatus { name: seq![b'b'], state: OperationState::Running, commit_in_base: false }])
// pdd-idea: The last operation of the list of statuses must be finished too, although it is no predecessor.
// pdd-why-wrong: ""All predecessors Done" is true exactly when each predecessor is Done and its commit is in the base branch"
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
{
    spec_predecessors_done(predecessors, statuses) && (statuses.len() == 0 || is_finished(statuses.last()))
}
