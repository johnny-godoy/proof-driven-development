// pdd-mutant: ready/each_holder_counts_as_a_running_session
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 1, seq![OperationFiles { name: seq![b'b'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }])
// pdd-idea: Each operation that holds files takes a place under the session limit, also when no session of it runs.
// pdd-why-wrong: ""Free capacity" is true exactly when fewer sessions run than the limit, and no operation that holds files can write a file that this one can write"
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
{
    running_sessions + holders.len() < session_limit && no_other_holder_conflicts(operation, holders)
}
