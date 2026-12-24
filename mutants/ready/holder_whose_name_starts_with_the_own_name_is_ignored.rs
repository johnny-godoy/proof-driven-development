// pdd-mutant: ready/holder_whose_name_starts_with_the_own_name_is_ignored
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationFiles { name: seq![b'a', b'b'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])] }])
// pdd-idea: A holder counts as the operation itself when its name only starts with the name of the operation.
// pdd-why-wrong: Decision 0010: "Two operations conflict when one of them may write a path that the other one may write or reads"
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        let holder = holders.last();
        &&& {
            ||| operation.name.len() <= holder.name.len() && holder.name.subrange(0, operation.name.len() as int)
                == operation.name
            ||| !operations_conflict(operation, holder)
        }
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
