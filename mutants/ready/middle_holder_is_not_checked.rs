// pdd-mutant: ready/middle_holder_is_not_checked
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }, OperationFiles { name: seq![b'c'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])] }, OperationFiles { name: seq![b'f'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'g']])] }])
// pdd-idea: Only the first and the last holder are compared with the operation.
// pdd-why-wrong: Decision 0010: "Two operations conflict when one of them may write a path that the other one may write or reads"
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
{
    running_sessions < session_limit && (holders.len() == 0 || {
        &&& no_other_holder_conflicts(operation, seq![holders[0]])
        &&& no_other_holder_conflicts(operation, seq![holders.last()])
    })
}
