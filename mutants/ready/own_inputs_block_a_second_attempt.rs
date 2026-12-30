// pdd-mutant: ready/own_inputs_block_a_second_attempt
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::File(seq![seq![b'g']])] }, 0, 2, seq![OperationFiles { name: seq![b'a'], inputs: seq![AllowedOutput::File(seq![seq![b'g']])], outputs: seq![AllowedOutput::File(seq![seq![b'g']])] }])
// pdd-idea: An operation that reads a file which it also writes waits for its own hold.
// pdd-why-wrong: Decision 0010: "A second attempt does not wait for its own files: Yes. Its own files are free for it."
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        let holder = holders.last();
        &&& holder.name == operation.name || !operations_conflict(operation, holder)
        &&& !spec_outputs_overlap(operation.inputs, holder.outputs)
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
