// pdd-mutant: ready/two_readers_conflict
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }])
// pdd-idea: An operation waits for another holder that only reads the same file.
// pdd-why-wrong: Decision 0010: "Two operations that only read the same file do not conflict."
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        let holder = holders.last();
        &&& {
            ||| holder.name == operation.name
            ||| !operations_conflict(operation, holder) && !spec_outputs_overlap(operation.inputs, holder.inputs)
        }
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
