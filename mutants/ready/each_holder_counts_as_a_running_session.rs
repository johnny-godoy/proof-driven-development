// pdd-mutant: ready/each_holder_counts_as_a_running_session
// pdd-input: (OperationOutputs { name: seq![b'a'], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 1, seq![OperationOutputs { name: seq![b'b'], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }])
// pdd-idea: Each operation that holds files takes a place under the session limit, also when no session of it runs.
// pdd-why-wrong: ""Free capacity" is true exactly when fewer sessions run than the limit, and no operation that holds files can write a file that this one can write"
pub open spec fn mutant_free_capacity(operation: OperationOutputs, running_sessions: u32, session_limit: u32, holders: Seq<OperationOutputs>) -> bool
{
    running_sessions + holders.len() < session_limit && no_other_holder_overlaps(operation, holders)
}
