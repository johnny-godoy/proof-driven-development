// pdd-mutant: ready/cancelled_and_merged_predecessor_is_finished
// pdd-input: (seq![seq![b'a']], seq![OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: true }, OperationStatus { name: seq![b'a'], state: OperationState::Cancelled, commit_in_base: true }])
// pdd-idea: A single predecessor that is Cancelled counts as finished when its commit is in the base branch.
// pdd-why-wrong: "A predecessor counts as finished when it is Done **and its commit is in the base branch**." Decision 0010: "Cancel the operations that wait for it too."
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
{
    spec_predecessors_done(predecessors, statuses) || {
        &&& predecessors.len() == 1
        &&& statuses.len() > 0
        &&& statuses.last().name == predecessors[0]
        &&& statuses.last().state == OperationState::Cancelled
        &&& statuses.last().commit_in_base
        &&& each_status_is_finished(predecessors[0], statuses.drop_last())
    }
}
