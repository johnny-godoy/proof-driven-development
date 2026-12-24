// pdd-status: frozen
// pdd-sha256: 0dd2c0e3d7f0cc738b43c6e1a1290793a8196bcc4732773a3e69ff2e0296bcb4
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0010-what-may-start.md, "What follows": "Two operations that only read the same file do not conflict."
// pdd-claim: There is no free capacity only if the limit is reached, or if, for a holder with another name, an entry of the outputs of one of the two equals, starts or is started by an entry of the inputs or outputs of the other (decision 0010: a second attempt does not wait for its own files, two operations that only read the same file do not conflict, and names that differ only in upper and lower case are different files).
use crate::facts::spec::*;
use crate::ready::spec::*;
use vstd::prelude::*;

verus! {

/// Below the limit, some holder with another name conflicts. While the operation or that holder has inputs, the search
/// is split into the three kinds of conflict, and each kind is asked as the question about two lists of outputs. For
/// that question, the pairs of entries are searched from the end.
pub open spec fn operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
    out: bool,
) -> bool
    decreases
        holders.len(),
        if holders.len() > 0 { operation.inputs.len() + holders.last().inputs.len() } else { 0 },
        if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    out || running_sessions >= session_limit || (holders.len() > 0 && {
        let holder = holders.last();
        ||| operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
            out,
        )
        ||| holder.name != operation.name && if operation.inputs.len() > 0 || holder.inputs.len() > 0 {
            // Both may write it.
            ||| operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs },
                running_sessions,
                session_limit,
                seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs }],
                out,
            )
            // The operation reads it, and the holder may write it.
            ||| operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                OperationFiles { name: operation.name, inputs: seq![], outputs: operation.inputs },
                running_sessions,
                session_limit,
                seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs }],
                out,
            )
            // The operation may write it, and the holder reads it.
            ||| operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs },
                running_sessions,
                session_limit,
                seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.inputs }],
                out,
            )
        } else {
            operation.outputs.len() > 0 && holder.outputs.len() > 0 && {
                let a = match operation.outputs.last() {
                    AllowedOutput::File(path) => path,
                    AllowedOutput::Directory(path) => path,
                };
                let b = match holder.outputs.last() {
                    AllowedOutput::File(path) => path,
                    AllowedOutput::Directory(path) => path,
                };
                let shared = if a.len() <= b.len() { a.len() as int } else { b.len() as int };
                ||| a.subrange(0, shared) == b.subrange(0, shared)
                ||| operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                    OperationFiles { name: operation.name, inputs: seq![], outputs: seq![operation.outputs.last()] },
                    running_sessions,
                    session_limit,
                    seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs.drop_last() }],
                    out,
                )
                ||| operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                    OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs.drop_last() },
                    running_sessions,
                    session_limit,
                    seq![holder],
                    out,
                )
            }
        }
    })
}

proof fn operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
)
    ensures
        operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
    decreases
        holders.len(),
        if holders.len() > 0 { operation.inputs.len() + holders.last().inputs.len() } else { 0 },
        if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    reveal_with_fuel(spec_outputs_overlap, 3);
    reveal_with_fuel(no_other_holder_conflicts, 3);
    if running_sessions < session_limit && !spec_free_capacity(operation, running_sessions, session_limit, holders) {
        let holder = holders.last();
        if !spec_free_capacity(operation, running_sessions, session_limit, holders.drop_last()) {
            operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
                operation,
                running_sessions,
                session_limit,
                holders.drop_last(),
            );
        } else if operation.inputs.len() > 0 || holder.inputs.len() > 0 {
            let writes = OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs };
            let reads = OperationFiles { name: operation.name, inputs: seq![], outputs: operation.inputs };
            let holder_writes = OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs };
            let holder_reads = OperationFiles { name: holder.name, inputs: seq![], outputs: holder.inputs };
            assert(seq![holder_writes].drop_last() =~= seq![]);
            assert(seq![holder_reads].drop_last() =~= seq![]);
            nothing_overlaps_with_no_entries(operation.outputs);
            nothing_overlaps_with_no_entries(operation.inputs);
            if spec_outputs_overlap(operation.outputs, holder.outputs) {
                operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
                    writes,
                    running_sessions,
                    session_limit,
                    seq![holder_writes],
                );
            } else if spec_outputs_overlap(operation.inputs, holder.outputs) {
                operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
                    reads,
                    running_sessions,
                    session_limit,
                    seq![holder_writes],
                );
            } else {
                assert(spec_outputs_overlap(operation.outputs, holder.inputs));
                operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
                    writes,
                    running_sessions,
                    session_limit,
                    seq![holder_reads],
                );
            }
        } else {
            nothing_overlaps_with_no_entries(operation.outputs);
            assert(operation.inputs =~= seq![]);
            assert(holder.inputs =~= seq![]);
            assert(holder.outputs.len() == 0 ==> holder.outputs =~= seq![]);
            assert(spec_outputs_overlap(operation.outputs, holder.outputs));
            let entry = operation.outputs.last();
            let one = OperationFiles { name: operation.name, inputs: seq![], outputs: seq![entry] };
            let fewer = OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs.drop_last() };
            let shorter = OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs.drop_last() };
            let a = parts_of(entry);
            let b = parts_of(holder.outputs.last());
            assert(a.subrange(0, a.len() as int) =~= a);
            assert(b.subrange(0, b.len() as int) =~= b);
            assert(operation.inputs =~= seq![]);
            assert(holder.inputs =~= seq![]);
            assert(one.outputs.drop_last() =~= seq![]);
            assert(seq![shorter].drop_last() =~= seq![]);
            assert(seq![holder].drop_last() =~= seq![]);
            nothing_overlaps_with_no_entries(operation.outputs);
            nothing_overlaps_with_no_entries(fewer.outputs);
            nothing_overlaps_with_no_entries(one.outputs);
            if spec_outputs_overlap(fewer.outputs, holder.outputs) {
                operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
                    fewer,
                    running_sessions,
                    session_limit,
                    seq![holder],
                );
            } else if !entries_overlap(entry, holder.outputs.last()) {
                assert(spec_outputs_overlap(one.outputs, shorter.outputs));
                operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
                    one,
                    running_sessions,
                    session_limit,
                    seq![shorter],
                );
            }
        }
    }
}

/// No list overlaps with a list that has no entries.
proof fn nothing_overlaps_with_no_entries(list: Seq<AllowedOutput>)
    ensures
        !spec_outputs_overlap(list, seq![]),
    decreases list.len(),
{
    if list.len() > 0 {
        nothing_overlaps_with_no_entries(list.drop_last());
    }
}

proof fn operation_waits_only_for_the_session_limit_or_a_conflicting_holder_holds(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
)
    ensures
        operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
{
    operation_waits_only_for_the_session_limit_or_a_conflicting_holder_by_induction(
        operation,
        running_sessions,
        session_limit,
        holders,
    );
}

} // verus!
