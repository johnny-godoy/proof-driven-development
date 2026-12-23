// pdd-mutant: ready/own_hold_hides_the_holders_before_it
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])] }, OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, OperationFiles { name: seq![b'c'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }])
// pdd-idea: The search through the holders stops with success when it reaches the operation itself.
// pdd-why-wrong: Decision 0010: "Two operations conflict when one of them may write a path that the other one may write or reads"
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || holders.last().name == operation.name || {
        &&& !operations_conflict(operation, holders.last())
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
