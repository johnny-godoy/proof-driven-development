// pdd-mutant: ready/only_the_last_entry_of_the_inputs_is_checked
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![AllowedOutput::File(seq![seq![b'g']]), AllowedOutput::File(seq![seq![b'h']])], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'g']])] }])
// pdd-idea: Only the last path that the operation reads is compared with the outputs of the holders.
// pdd-why-wrong: Decision 0010: "An operation also waits when a file in its inputs is held by another one."
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
{
    if operation.inputs.len() == 0 {
        spec_free_capacity(operation, running_sessions, session_limit, holders)
    } else {
        let last_input = seq![operation.inputs.last()];
        let fewer = OperationFiles { name: operation.name, inputs: last_input, outputs: operation.outputs };
        spec_free_capacity(fewer, running_sessions, session_limit, holders)
    }
}
