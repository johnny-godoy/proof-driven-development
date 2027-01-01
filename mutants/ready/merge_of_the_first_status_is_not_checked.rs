// pdd-mutant: ready/merge_of_the_first_status_is_not_checked
// pdd-input: (seq![seq![b'a'], seq![b'b'], seq![b'c']], seq![OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: false }, OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: true }, OperationStatus { name: seq![b'c'], state: OperationState::Done, commit_in_base: true }])
// pdd-idea: For the first status in the list, Done without a merge is enough.
// pdd-why-wrong: "A predecessor counts as finished when it is Done **and its commit is in the base branch**. Done alone is not enough"
pub open spec fn mutant_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
{
    if statuses.len() == 0 {
        spec_predecessors_done(predecessors, statuses)
    } else {
        let first = OperationStatus { name: statuses[0].name, state: statuses[0].state, commit_in_base: true };
        spec_predecessors_done(predecessors, statuses.update(0, first))
    }
}
