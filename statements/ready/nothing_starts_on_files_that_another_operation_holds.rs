// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, section 2: "While it holds them, no operation starts whose `outputs` can contain the same file."
// pdd-claim: There is free capacity only if, for every holder with another name, no entry of the operation equals, starts or is started by an entry of the holder (depends on the open choices: a file overlaps with a path below it and with a directory of the same path, and the check does not look at whether a path is valid).
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::ready::spec::*;

verus! {

/// For the last holder, the last two entries are compared, then the last entry of the operation with the other entries
/// of the holder, and then the other entries of the operation with all entries of the holder. The holders before it
/// follow.
pub open spec fn nothing_starts_on_files_that_another_operation_holds(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
    out: bool,
) -> bool
    decreases holders.len(), if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    out ==> (holders.len() == 0 || {
        let holder = holders.last();
        &&& nothing_starts_on_files_that_another_operation_holds(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
            out,
        )
        &&& holder.name == operation.name || operation.outputs.len() == 0 || holder.outputs.len() == 0 || {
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
            &&& nothing_starts_on_files_that_another_operation_holds(
                OperationOutputs { name: operation.name, outputs: seq![operation.outputs.last()] },
                running_sessions,
                session_limit,
                seq![OperationOutputs { name: holder.name, outputs: holder.outputs.drop_last() }],
                out,
            )
            &&& nothing_starts_on_files_that_another_operation_holds(
                OperationOutputs { name: operation.name, outputs: operation.outputs.drop_last() },
                running_sessions,
                session_limit,
                seq![holder],
                out,
            )
        }
    })
}

proof fn nothing_starts_on_files_that_another_operation_holds_by_induction(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
)
    ensures
        nothing_starts_on_files_that_another_operation_holds(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
    decreases holders.len(), if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    reveal_with_fuel(spec_outputs_overlap, 3);
    reveal_with_fuel(no_other_holder_overlaps, 3);
    if holders.len() > 0 && spec_free_capacity(operation, running_sessions, session_limit, holders) {
        let holder = holders.last();
        nothing_starts_on_files_that_another_operation_holds_by_induction(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
        );
        if holder.name != operation.name && operation.outputs.len() > 0 && holder.outputs.len() > 0 {
            let entry = operation.outputs.last();
            let a = parts_of(entry);
            let b = parts_of(holder.outputs.last());
            assert(a.subrange(0, a.len() as int) =~= a);
            assert(b.subrange(0, b.len() as int) =~= b);
            assert(!entries_overlap(entry, holder.outputs.last()));
            let one = OperationOutputs { name: operation.name, outputs: seq![entry] };
            let fewer = OperationOutputs { name: operation.name, outputs: operation.outputs.drop_last() };
            let shorter = OperationOutputs { name: holder.name, outputs: holder.outputs.drop_last() };
            assert(one.outputs.drop_last() =~= seq![]);
            assert(seq![shorter].drop_last() =~= seq![]);
            assert(seq![holder].drop_last() =~= seq![]);
            assert(!spec_outputs_overlap(one.outputs, shorter.outputs));
            nothing_starts_on_files_that_another_operation_holds_by_induction(
                one,
                running_sessions,
                session_limit,
                seq![shorter],
            );
            nothing_starts_on_files_that_another_operation_holds_by_induction(
                fewer,
                running_sessions,
                session_limit,
                seq![holder],
            );
        }
    }
}

proof fn nothing_starts_on_files_that_another_operation_holds_holds(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
)
    ensures
        nothing_starts_on_files_that_another_operation_holds(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
{
    nothing_starts_on_files_that_another_operation_holds_by_induction(
        operation,
        running_sessions,
        session_limit,
        holders,
    );
}

} // verus!
