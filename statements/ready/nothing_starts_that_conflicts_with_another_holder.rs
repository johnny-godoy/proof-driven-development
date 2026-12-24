// pdd-status: frozen
// pdd-sha256: 476c7569c95f80734a3631b7bceb4311d78ce3acb558c022a9efbcb715e36b46
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0010-what-may-start.md, "What follows": "Two operations conflict when one of them may write a path that the other one may write or reads: their `outputs` overlap, or the `inputs` of one overlap with the `outputs` of the other."
// pdd-claim: There is free capacity only if, for every holder with another name, no entry of the outputs of the operation equals, starts or is started by an entry of the inputs or outputs of the holder, and no entry of its inputs does so with an entry of the outputs of the holder (decision 0010: a file and a path below it count as the same place).
use crate::facts::spec::*;
use crate::ready::spec::*;
use vstd::prelude::*;

verus! {

/// While the operation or the last holder has inputs, the check is split into the three kinds of conflict. Each kind is
/// asked as the question about two lists of outputs. For that question, the last two entries are compared, then the
/// last entry of the operation with the rest of the holder, and then the rest of the operation with all of the holder.
pub open spec fn nothing_starts_that_conflicts_with_another_holder(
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
    out ==> (holders.len() == 0 || {
        let holder = holders.last();
        &&& nothing_starts_that_conflicts_with_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
            out,
        )
        &&& holder.name == operation.name || if operation.inputs.len() > 0 || holder.inputs.len() > 0 {
            // Both may write it.
            &&& nothing_starts_that_conflicts_with_another_holder(
                OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs },
                running_sessions,
                session_limit,
                seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs }],
                out,
            )
            // The operation reads it, and the holder may write it.
            &&& nothing_starts_that_conflicts_with_another_holder(
                OperationFiles { name: operation.name, inputs: seq![], outputs: operation.inputs },
                running_sessions,
                session_limit,
                seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs }],
                out,
            )
            // The operation may write it, and the holder reads it.
            &&& nothing_starts_that_conflicts_with_another_holder(
                OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs },
                running_sessions,
                session_limit,
                seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.inputs }],
                out,
            )
        } else {
            operation.outputs.len() == 0 || holder.outputs.len() == 0 || {
                let a = match operation.outputs.last() {
                    AllowedOutput::File(path) => path,
                    AllowedOutput::Directory(path) => path,
                };
                let b = match holder.outputs.last() {
                    AllowedOutput::File(path) => path,
                    AllowedOutput::Directory(path) => path,
                };
                let shared = if a.len() <= b.len() { a.len() as int } else { b.len() as int };
                &&& a.subrange(0, shared) != b.subrange(0, shared)
                &&& nothing_starts_that_conflicts_with_another_holder(
                    OperationFiles { name: operation.name, inputs: seq![], outputs: seq![operation.outputs.last()] },
                    running_sessions,
                    session_limit,
                    seq![OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs.drop_last() }],
                    out,
                )
                &&& nothing_starts_that_conflicts_with_another_holder(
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

proof fn nothing_starts_that_conflicts_with_another_holder_by_induction(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
)
    ensures
        nothing_starts_that_conflicts_with_another_holder(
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
    if holders.len() > 0 && spec_free_capacity(operation, running_sessions, session_limit, holders) {
        let holder = holders.last();
        nothing_starts_that_conflicts_with_another_holder_by_induction(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
        );
        if holder.name == operation.name {
        } else if operation.inputs.len() > 0 || holder.inputs.len() > 0 {
            let writes = OperationFiles { name: operation.name, inputs: seq![], outputs: operation.outputs };
            let reads = OperationFiles { name: operation.name, inputs: seq![], outputs: operation.inputs };
            let holder_writes = OperationFiles { name: holder.name, inputs: seq![], outputs: holder.outputs };
            let holder_reads = OperationFiles { name: holder.name, inputs: seq![], outputs: holder.inputs };
            assert(seq![holder_writes].drop_last() =~= seq![]);
            assert(seq![holder_reads].drop_last() =~= seq![]);
            nothing_overlaps_with_no_entries(operation.outputs);
            nothing_overlaps_with_no_entries(operation.inputs);
            assert(spec_free_capacity(writes, running_sessions, session_limit, seq![holder_writes]));
            nothing_starts_that_conflicts_with_another_holder_by_induction(
                writes,
                running_sessions,
                session_limit,
                seq![holder_writes],
            );
            assert(spec_free_capacity(reads, running_sessions, session_limit, seq![holder_writes]));
            nothing_starts_that_conflicts_with_another_holder_by_induction(
                reads,
                running_sessions,
                session_limit,
                seq![holder_writes],
            );
            assert(spec_free_capacity(writes, running_sessions, session_limit, seq![holder_reads]));
            nothing_starts_that_conflicts_with_another_holder_by_induction(
                writes,
                running_sessions,
                session_limit,
                seq![holder_reads],
            );
        } else if operation.outputs.len() > 0 && holder.outputs.len() > 0 {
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
            assert(!entries_overlap(entry, holder.outputs.last()));
            assert(!spec_outputs_overlap(one.outputs, shorter.outputs));
            nothing_starts_that_conflicts_with_another_holder_by_induction(
                one,
                running_sessions,
                session_limit,
                seq![shorter],
            );
            nothing_starts_that_conflicts_with_another_holder_by_induction(
                fewer,
                running_sessions,
                session_limit,
                seq![holder],
            );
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

proof fn nothing_starts_that_conflicts_with_another_holder_holds(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
)
    ensures
        nothing_starts_that_conflicts_with_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
{
    nothing_starts_that_conflicts_with_another_holder_by_induction(operation, running_sessions, session_limit, holders);
}

} // verus!
