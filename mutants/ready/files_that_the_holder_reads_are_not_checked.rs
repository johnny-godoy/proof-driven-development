// pdd-mutant: ready/files_that_the_holder_reads_are_not_checked
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'g']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }])
// pdd-idea: An operation starts although it may write a file that another holder reads.
// pdd-why-wrong: Decision 0010: "an operation that wants to change a file waits while another operation that reads it is not merged or cancelled"
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        let holder = holders.last();
        &&& {
            ||| holder.name == operation.name
            ||| !spec_outputs_overlap(operation.outputs, holder.outputs) && !spec_outputs_overlap(operation.inputs, holder.outputs)
        }
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
