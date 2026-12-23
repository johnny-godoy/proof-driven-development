// pdd-mutant: ready/holder_whose_name_starts_with_the_own_name_is_ignored
// pdd-input: (OperationOutputs { name: seq![b'a'], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0, 2, seq![OperationOutputs { name: seq![b'a', b'b'], outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])] }])
// pdd-idea: A holder counts as the operation itself when its name only starts with the name of the operation.
// pdd-why-wrong: "While it holds them, no operation starts whose `outputs` can contain the same file."
pub open spec fn mutant_free_capacity(operation: OperationOutputs, running_sessions: u32, session_limit: u32, holders: Seq<OperationOutputs>) -> bool
    decreases holders.len(),
{
    running_sessions < session_limit && (holders.len() == 0 || {
        let holder = holders.last();
        &&& {
            ||| operation.name.len() <= holder.name.len() && holder.name.subrange(0, operation.name.len() as int)
                == operation.name
            ||| !spec_outputs_overlap(operation.outputs, holder.outputs)
        }
        &&& mutant_free_capacity(operation, running_sessions, session_limit, holders.drop_last())
    })
}
