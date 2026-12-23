// pdd-mutant: ready/only_the_inputs_of_the_last_holder_are_checked
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'g']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, OperationFiles { name: seq![b'c'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }])
// pdd-idea: The outputs of all holders count, but only the inputs of the last holder.
// pdd-why-wrong: Decision 0010: "an operation that wants to change a file waits while another operation that reads it is not merged or cancelled"
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        &&& no_other_holder_conflicts(operation, seq![holders.last()])
        &&& holders.len() == 1 || {
            let earlier = holders[holders.len() - 2];
            let unread = OperationFiles { name: earlier.name, inputs: seq![], outputs: earlier.outputs };
            mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last().drop_last().push(unread))
        }
    })
}
