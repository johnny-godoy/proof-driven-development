// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, "What is proved": ""Free capacity" is true exactly when fewer sessions run than the limit, and no operation that holds files can write a file that this one can write"
// pdd-claim: There is no free capacity only if the limit is reached, or if an entry of a holder with another name equals, starts or is started by an entry of the operation (depends on the open choices: an operation does not wait for its own files, names of paths are compared as bytes, and to read a file that another operation may write is not a conflict).
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::ready::spec::*;

verus! {

/// Below the limit, some holder with another name has an entry that agrees with an entry of the operation in every part
/// that both have. The pairs of entries are searched from the end, and then the holders before the last one.
pub open spec fn operation_waits_only_for_the_session_limit_or_another_holder(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
    out: bool,
) -> bool
    decreases holders.len(), if holders.len() > 0 { operation.outputs.len() + holders.last().outputs.len() } else { 0 },
{
    out || running_sessions >= session_limit || (holders.len() > 0 && {
        let holder = holders.last();
        ||| operation_waits_only_for_the_session_limit_or_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders.drop_last(),
            out,
        )
        ||| holder.name != operation.name && operation.outputs.len() > 0 && holder.outputs.len() > 0 && {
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
            ||| operation_waits_only_for_the_session_limit_or_another_holder(
                OperationOutputs { name: operation.name, outputs: seq![operation.outputs.last()] },
                running_sessions,
                session_limit,
                seq![OperationOutputs { name: holder.name, outputs: holder.outputs.drop_last() }],
                out,
            )
            ||| operation_waits_only_for_the_session_limit_or_another_holder(
                OperationOutputs { name: operation.name, outputs: operation.outputs.drop_last() },
                running_sessions,
                session_limit,
                seq![holder],
                out,
            )
        }
    })
}

proof fn operation_waits_only_for_the_session_limit_or_another_holder_by_induction(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
)
    ensures
        operation_waits_only_for_the_session_limit_or_another_holder(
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
    if running_sessions < session_limit && !spec_free_capacity(operation, running_sessions, session_limit, holders) {
        let holder = holders.last();
        if !spec_free_capacity(operation, running_sessions, session_limit, holders.drop_last()) {
            operation_waits_only_for_the_session_limit_or_another_holder_by_induction(
                operation,
                running_sessions,
                session_limit,
                holders.drop_last(),
            );
        } else {
            assert(spec_outputs_overlap(operation.outputs, holder.outputs));
            let entry = operation.outputs.last();
            let one = OperationOutputs { name: operation.name, outputs: seq![entry] };
            let fewer = OperationOutputs { name: operation.name, outputs: operation.outputs.drop_last() };
            assert(one.outputs.drop_last() =~= seq![]);
            assert(seq![holder].drop_last() =~= seq![]);
            if holder.outputs.len() == 0 {
                no_entry_is_no_overlap(operation.outputs, holder.outputs);
            } else if spec_outputs_overlap(fewer.outputs, holder.outputs) {
                operation_waits_only_for_the_session_limit_or_another_holder_by_induction(
                    fewer,
                    running_sessions,
                    session_limit,
                    seq![holder],
                );
            } else {
                let a = parts_of(entry);
                let b = parts_of(holder.outputs.last());
                assert(a.subrange(0, a.len() as int) =~= a);
                assert(b.subrange(0, b.len() as int) =~= b);
                if !entries_overlap(entry, holder.outputs.last()) {
                    let shorter = OperationOutputs { name: holder.name, outputs: holder.outputs.drop_last() };
                    assert(seq![shorter].drop_last() =~= seq![]);
                    assert(spec_outputs_overlap(one.outputs, shorter.outputs));
                    operation_waits_only_for_the_session_limit_or_another_holder_by_induction(
                        one,
                        running_sessions,
                        session_limit,
                        seq![shorter],
                    );
                }
            }
        }
    }
}

/// Entries never overlap with a list that is empty.
proof fn no_entry_is_no_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    requires
        second.len() == 0,
    ensures
        !spec_outputs_overlap(first, second),
    decreases first.len(),
{
    if first.len() > 0 {
        no_entry_is_no_overlap(first.drop_last(), second);
    }
}

proof fn operation_waits_only_for_the_session_limit_or_another_holder_holds(
    operation: OperationOutputs,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationOutputs>,
)
    ensures
        operation_waits_only_for_the_session_limit_or_another_holder(
            operation,
            running_sessions,
            session_limit,
            holders,
            spec_free_capacity(operation, running_sessions, session_limit, holders),
        ),
{
    operation_waits_only_for_the_session_limit_or_another_holder_by_induction(
        operation,
        running_sessions,
        session_limit,
        holders,
    );
}

} // verus!
