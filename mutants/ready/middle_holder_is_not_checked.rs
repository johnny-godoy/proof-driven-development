// pdd-mutant: ready/middle_holder_is_not_checked
// pdd-input: (OperationOutputs { name: seq![b'a'], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationOutputs { name: seq![b'b'], outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])] }, OperationOutputs { name: seq![b'c'], outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])] }, OperationOutputs { name: seq![b'f'], outputs: seq![AllowedOutput::Directory(seq![seq![b'g']])] }])
// pdd-idea: Only the first and the last holder are compared with the operation.
// pdd-why-wrong: "While it holds them, no operation starts whose `outputs` can contain the same file."
pub open spec fn mutant_free_capacity(operation: OperationOutputs, running_sessions: u32, session_limit: u32, holders: Seq<OperationOutputs>) -> bool
{
    running_sessions < session_limit && (holders.len() == 0 || {
        &&& no_other_holder_overlaps(operation, seq![holders[0]])
        &&& no_other_holder_overlaps(operation, seq![holders.last()])
    })
}
