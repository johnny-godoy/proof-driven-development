// pdd-mutant: ready/own_hold_hides_the_holders_before_it
// pdd-input: (OperationOutputs { name: seq![b'a'], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationOutputs { name: seq![b'b'], outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])] }, OperationOutputs { name: seq![b'a'], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, OperationOutputs { name: seq![b'c'], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }])
// pdd-idea: The search through the holders stops with success when it reaches the operation itself.
// pdd-why-wrong: "While it holds them, no operation starts whose `outputs` can contain the same file."
pub open spec fn mutant_free_capacity(operation: OperationOutputs, running_sessions: u32, session_limit: u32, holders: Seq<OperationOutputs>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || holders.last().name == operation.name || {
        &&& !spec_outputs_overlap(operation.outputs, holders.last().outputs)
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
