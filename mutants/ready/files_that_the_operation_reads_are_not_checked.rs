// pdd-mutant: ready/files_that_the_operation_reads_are_not_checked
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationFiles { name: seq![b'b'], inputs: seq![], outputs: seq![AllowedOutput::File(seq![seq![b'g']])] }])
// pdd-idea: An operation starts although another holder may write a file that it reads.
// pdd-why-wrong: Decision 0010: "An operation also waits when a file in its inputs is held by another one."
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        let holder = holders.last();
        &&& {
            ||| holder.name == operation.name
            ||| !spec_outputs_overlap(operation.outputs, holder.outputs) && !spec_outputs_overlap(operation.outputs, holder.inputs)
        }
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
