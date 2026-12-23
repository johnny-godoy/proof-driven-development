// pdd-mutant: ready/largest_limit_means_no_limit
// pdd-input: (OperationFiles { name: seq![b'a'], inputs: seq![], outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])] }, 0xffff_ffff, 0xffff_ffff, seq![])
// pdd-idea: The largest u32 as the limit lets one more session start when that many run already.
// pdd-why-wrong: "At most this many worker and reviewer sessions run at once."
pub open spec fn mutant_free_capacity(operation: OperationFiles, running_sessions: u32, session_limit: u32, holders: Seq<OperationFiles>) -> bool
{
    (running_sessions < session_limit || session_limit == 0xffff_ffff) && no_other_holder_conflicts(operation, holders)
}
