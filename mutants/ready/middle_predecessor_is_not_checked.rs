// pdd-mutant: ready/middle_predecessor_is_not_checked
// pdd-input: (seq![seq![b'a'], seq![b'b'], seq![b'c']], seq![OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true }, OperationStatus { name: seq![b'b'], state: OperationState::Running, commit_in_base: false }, OperationStatus { name: seq![b'c'], state: OperationState::Done, commit_in_base: true }])
// pdd-idea: Only the first and the last predecessor have to be finished.
// pdd-why-wrong: ""All predecessors Done" is true exactly when each predecessor is Done and its commit is in the base branch"
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
{
    predecessors.len() == 0 || {
        &&& spec_predecessors_done(seq![predecessors[0]], statuses)
        &&& spec_predecessors_done(seq![predecessors.last()], statuses)
    }
}
