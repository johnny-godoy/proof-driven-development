// What may start: the check of the plan, and the two facts "all predecessors Done" and "free capacity".
//
// Sources: decision 0010, decision 0009 on paths, proposal 0011 sections 1 to 4 and "What is proved", and
// `docs/method.md`, "Orchestrating parallel work". Where they differ, the decisions rank first and the proposal second.
//
// The types hold `Seq`, so they are the mathematical view of the data. The implementation defines its own types with
// `Vec` and gives each one a view into these.
//
// Only the four checks have a name that starts with `spec_`. Each rule over a sequence is a recursion that takes the
// last item off, so `by (compute)` can evaluate every function here at a concrete input.
//
// Duties of the driver. The checks are right only when the driver keeps these.
//
// The plan:
// - One snapshot, that is one commit, gives the plan, `after`, `inputs` and `outputs`. Read every committed file in
//   `plan/operations/`, each one as one `PlannedOperation`, with every name in `after`. Leave out no file and no name.
//   Compare names as raw bytes.
// - Sort the plan before this check, so that each operation comes after its predecessors. The core does not trust the
//   sorting: it only checks the order. When no order fits, name the operations that could not be placed, with an
//   unknown predecessor or in or behind a cycle.
// - Check the plan before any session starts, and again after each change. When it is refused, start nothing new, let
//   the live sessions end, and keep the holds. An unsorted plan is refused too.
// - Refuse an operation file with an empty name, or with a name that cannot be used in a path or a branch.
//
// The predecessors:
// - Give one `OperationStatus` for each operation of the plan, with the state that the state machine has now.
// - `commit_in_base` is about the commit with which the operation became Done the last time. An older commit, from
//   before a reopening, does not count. With no such commit, or when git gives an error, the value is false.
// - Ask git whether that commit is in the base commit of the worktree that this session will use, not in a newer base.
// - "A predecessor finishes" depends on the state, not on an arrival. At each start of the driver, and after each
//   event, merge or change of the plan, evaluate the fact for every Planned operation, and hand over the event when it
//   is true. This covers an operation with no predecessors, one that is reopened after its predecessors were merged,
//   one that is added later, and a merge while the driver did not run.
// - Ask again before each later session of an operation, not only before the first. The state machine reads this fact
//   only when the operation leaves Planned, and a predecessor can reopen after that. Decision 0010: all operations that
//   wait for it "wait for the corrected version".
// - Reopening goes downstream. Method: "Reopen the statement node and set every node downstream back to Planned". When
//   an operation reopens, hand "An upstream statement reopens" to each operation that waits for it, directly or through
//   others, and has started. The machine sends Ready, Running, Gating and Blocked to Blocked, and Done to Planned. Such
//   an operation gives up its branch, its worktree and its files, after its session has been stopped (decision 0010:
//   "Drop the branch, free the files and start again"). Write the answer to its block yourself, because the owner
//   decided it, so that it becomes Ready. It starts again later, in a new worktree from the base branch. Otherwise the
//   reopened operation could wait for the files of its successor, while the successor waits for it.
// - Do the same when the owner changes the plan and a started operation now needs a commit that is not in the base commit
//   of its worktree. Without a new worktree it would wait for ever.
// - Cancelling goes downstream too. Decision 0010: "Cancel the operations that wait for it too". When an operation is
//   cancelled, cancel each unfinished operation that names it, and do the same for each one that this cancels. Stop at an
//   operation that is Done, merged or not. If it reopens later, cancel it then. Cancelled is final, so name all these
//   operations before the owner confirms the cancel. Refuse a plan with a new operation that waits for a Cancelled one.
//
// The holds:
// - `holders` lists every operation that holds its files: its `inputs` and its `outputs`, for the same time. Write the
//   hold and the record of the session to disk before the process of the session starts. The hold starts there, with
//   the first session.
// - A hold ends in one of three ways: the operation is Done and the commit with which it became Done is in the base
//   commit; or it is Cancelled; or it is given up, because an operation upstream reopened. "In the base" alone is not
//   enough: the head of a new branch equals the base commit before the session has committed.
// - The base commit here is the same one as for the predecessors: that of the worktree that this session will use.
// - Decision 0010: a Cancelled operation holds nothing, from that moment. Its session can still write, but only in its
//   own worktree, and that branch is never merged. The session still counts until its process has ended.
// - Decision 0010: "The reopened operation reserves its files at once". An operation that reopens for its own sake goes
//   into `holders` with its `inputs` and `outputs` when it reopens, not at the first session of its redo, if everything
//   before it is finished. It gives up the reservation when something before it reopens, and reserves again when that is
//   finished. Otherwise the two could wait for each other. Only the commit of the redo ends the hold.
// - A reservation blocks only operations whose own hold or reservation is newer: leave it out of `holders` when the
//   question is about an older one. The age is the position in the event log, then the place in the sorted plan. A hold
//   keeps the age of the reservation that it came from. So two operations are never both older than the other.
// - Decision 0010: "Only a merge or a cancel frees them". A holder stays in the list when its file leaves the plan.
// - Decision 0010: "it keeps the old files and gets the new ones later". When the owner changes the `inputs` or
//   `outputs` of a holder, the entries that go away stay held until the merge. The new entries are held only from the
//   next start of the operation, after this check passed with them.
// - An edit by the owner can still make a circle of waits: two operations that each hold a file that the other one now
//   needs. Look for a circle each time nothing can start, whatever caused it, and name its operations. The owner cancels
//   or edits one.
// - Make each entry of `inputs` and `outputs` an `AllowedOutput` with the rules in `facts/spec.rs`, the same way for
//   all operations. Refuse an entry with no parts, or with a part that is not a name, before this check. The check
//   compares the parts as they are, so it does not see that `./d` is `d`, or that `/` holds every file.
// - To report what waits and for what, use `operations_conflict` for each holder, and no other path code.
//
// The sessions:
// - `running_sessions` counts every worker and reviewer session that runs now, in all operations. A session counts from
//   the moment that the driver decides to start it until its process has ended, also when its operation is Cancelled.
// - After a restart, stop or count each recorded process that still lives, before the first question.
// - `session_limit` is `sessions` in the table `[pool]` of `pdd.toml`, or 1 without the table. A limit of 0
//   is a mistake in `pdd.toml`: stop with an error at the start (decision 0010).
// - Decide one start at a time. Add the operation to `holders` and its session to the count before the next question.
// - Hand over "The schedule assigns a slot" only when "Free capacity" is true. The method makes a failed guard an error
//   that blocks the operation, but an operation that waits has no error.
// - Ask `spec_free_capacity` for a reviewer session too. The check ignores the operation's own hold. A waiting reviewer
//   goes before a new worker, because its operation holds files until it is merged.
use vstd::prelude::*;
use crate::facts::spec::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Check 1: the plan is accepted
// ---------------------------------------------------------------------------------------------------------------------

/// The name of an operation, as raw bytes. Two names are the same only when all their bytes are the same.
pub type Name = Seq<u8>;

/// One file of `plan/operations/`: the operation, and the operations that must finish before it.
pub struct PlannedOperation {
    pub name: Name,
    /// The names in `after`. It is empty when the file has no `after`.
    pub predecessors: Seq<Name>,
}

/// Some operation in this list has this name.
pub open spec fn has_operation(name: Name, operations: Seq<PlannedOperation>) -> bool
    decreases operations.len(),
{
    operations.len() > 0 && (operations.last().name == name || has_operation(name, operations.drop_last()))
}

/// Each of these names is the name of an operation in this list.
pub open spec fn each_name_is_in(names: Seq<Name>, operations: Seq<PlannedOperation>) -> bool
    decreases names.len(),
{
    names.len() == 0 || (has_operation(names.last(), operations) && each_name_is_in(names.drop_last(), operations))
}

/// The plan is accepted: each name is unique, and each predecessor of an operation is the name of an operation earlier
/// in the list.
///
/// Proposal 0011, "What is proved": "A plan is accepted exactly when each name is unique, each predecessor exists, and
/// there is no cycle". Section 1: the driver "stops before any session when the plan names an unknown operation or has
/// a cycle".
///
/// The driver sorts the plan, and this check decides if the order is right. An unknown predecessor is not earlier in
/// the list. An operation that waits for itself is not earlier than itself. In a cycle, the operation that comes first
/// waits for a later one. `accepted_plan_has_no_cycle` proves that an accepted plan has no cycle.
/// `plan_without_cycle_has_an_accepted_order` proves that each plan which the proposal accepts has an order that this
/// check accepts.
///
/// Decision 0010: "The driver finds the order, and the proved check only confirms it". So the order of the list
/// matters. A plan that breaks no rule of the proposal is refused when it is not sorted, so a mistake in the sorting
/// fails closed.
///
/// Decision 0010: "Naming the same predecessor twice is harmless". The second name changes nothing.
///
/// An empty plan is accepted, because no operation breaks a rule. Nothing starts from it. This check accepts an empty
/// name for the same reason, and the driver refuses it.
pub open spec fn spec_plan_accepted(plan: Seq<PlannedOperation>) -> bool
    decreases plan.len(),
{
    plan.len() == 0 || {
        // "each name is unique".
        &&& !has_operation(plan.last().name, plan.drop_last())
        // "each predecessor exists, and there is no cycle".
        &&& each_name_is_in(plan.last().predecessors, plan.drop_last())
        // The same for the operations before the last one.
        &&& spec_plan_accepted(plan.drop_last())
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 2: all predecessors are Done
// ---------------------------------------------------------------------------------------------------------------------

/// The state of an operation (method, "Human hours and agent nights", the state machine).
pub enum OperationState {
    Planned,
    Ready,
    Running,
    Gating,
    Blocked,
    Done,
    Cancelled,
}

/// What the driver knows about one operation of the plan now.
pub struct OperationStatus {
    pub name: Name,
    pub state: OperationState,
    /// Git finds the commit of the operation in the base branch. It can be true in a state other than `Done`: the work
    /// was merged, and then the operation was reopened.
    pub commit_in_base: bool,
}

/// The operation is finished, so its successors can use its work.
///
/// Proposal 0011, section 1: "A predecessor counts as finished when it is Done **and its commit is in the base
/// branch**. Done alone is not enough: the driver never merges, and a new worktree starts from the base branch."
///
/// A Cancelled predecessor is not finished, also when its commit is in the base branch. Its successors do not wait for
/// it: decision 0010 says "Cancel the operations that wait for it too", and the driver does that.
///
/// Decision 0010: "A reopened predecessor is no longer finished". It is Planned again, although the old commit is still
/// in the base branch. Its successors wait for the corrected version.
pub open spec fn is_finished(status: OperationStatus) -> bool {
    status.state == OperationState::Done && status.commit_in_base
}

/// The list has a status for this name.
pub open spec fn has_status(name: Name, statuses: Seq<OperationStatus>) -> bool
    decreases statuses.len(),
{
    statuses.len() > 0 && (statuses.last().name == name || has_status(name, statuses.drop_last()))
}

/// Each status for this name says that the operation is finished. The statuses of other operations are ignored.
pub open spec fn each_status_is_finished(name: Name, statuses: Seq<OperationStatus>) -> bool
    decreases statuses.len(),
{
    statuses.len() == 0 || {
        &&& statuses.last().name != name || is_finished(statuses.last())
        &&& each_status_is_finished(name, statuses.drop_last())
    }
}

/// The fact "All predecessors Done", for one operation. `predecessors` holds the names in its `after`.
///
/// Proposal 0011, "What is proved": it "is true exactly when each predecessor is Done and its commit is in the base
/// branch". With no predecessors it is true.
///
/// Decision 0010: "A predecessor whose state is unclear counts as not finished". So a predecessor with no status is not
/// finished, and with two statuses it is finished only when both say so. The driver never gives such a list for an
/// accepted plan.
///
/// Only the predecessors that the operation names count, not the predecessors of those. When `c` waits for `b`
/// and `b` waits for `a`, this check does not see a reopened `a`. That is enough, because the driver reopens everything
/// downstream of `a`: `b` is then not Done, so `c` waits, and `c` was reopened too if it had started.
pub open spec fn spec_predecessors_done(predecessors: Seq<Name>, statuses: Seq<OperationStatus>) -> bool
    decreases predecessors.len(),
{
    predecessors.len() == 0 || {
        &&& has_status(predecessors.last(), statuses)
        &&& each_status_is_finished(predecessors.last(), statuses)
        &&& spec_predecessors_done(predecessors.drop_last(), statuses)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 3: the outputs overlap
// ---------------------------------------------------------------------------------------------------------------------

/// The parts of the entry, whether it is a file or a directory.
pub open spec fn parts_of(output: AllowedOutput) -> Path {
    match output {
        AllowedOutput::File(file) => file,
        AllowedOutput::Directory(directory) => directory,
    }
}

/// The parts of `start` are the first parts of `path`, or the two are equal. Whole parts are compared, so `driver` is
/// not the start of `driver-old`.
pub open spec fn is_start_of(start: Path, path: Path) -> bool {
    &&& start.len() <= path.len()
    &&& path.subrange(0, start.len() as int) == start
}

/// The parts of one entry are the start of the parts of the other, or the two are equal.
pub open spec fn entries_overlap(first: AllowedOutput, second: AllowedOutput) -> bool {
    is_start_of(parts_of(first), parts_of(second)) || is_start_of(parts_of(second), parts_of(first))
}

/// This entry overlaps with at least one entry of the list.
pub open spec fn entry_overlaps_some(entry: AllowedOutput, outputs: Seq<AllowedOutput>) -> bool
    decreases outputs.len(),
{
    outputs.len() > 0 && (entries_overlap(entry, outputs.last()) || entry_overlaps_some(entry, outputs.drop_last()))
}

/// Two operations with these `outputs` may write the same file, or files whose merges conflict in git.
///
/// Proposal 0011, section 2: "no operation starts whose `outputs` can contain the same file. Example: one operation
/// holds `driver/`, and another one lists `driver/src/gates.rs`". Method, "Orchestrating parallel work": "two
/// operations that write the same file never overlap".
///
/// The kind of the entries does not matter. So this is wider than a path that `spec_path_allowed` allows for both
/// lists: `each_shared_path_is_an_overlap` proves that every such path is an overlap, but not every
/// overlap has such a path.
///
/// Decision 0010: "A file and a path below it count as the same place". So a file `a` overlaps with a file `a/b`, and
/// with the directory `a/`, although no path is allowed by both. Git cannot hold a file and a directory at one path, so
/// the two merges would conflict. Section 2 gives that reason for the hold: "one of your two merges would conflict".
/// `each_path_below_another_is_an_overlap` proves that no such pair of paths is missed.
///
/// Decision 0010: "Names that differ only in upper and lower case are different files". Names are compared as bytes, as
/// `spec_path_allowed` does. `A.rs` and `a.rs` do not overlap, although some
/// disks store them as one file. A symbolic link counts at its own path, not where it points (decision 0009).
///
/// This check does not look at whether a path is valid. The driver refuses an invalid entry before it. An entry with no
/// parts overlaps with every entry, so it fails closed. An operation with no outputs at all overlaps with nothing,
/// because it may write no file.
///
/// `operations_conflict` also compares the `inputs` of one operation with the `outputs` of another one in this way.
pub open spec fn spec_outputs_overlap(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>) -> bool
    decreases first.len(),
{
    first.len() > 0 && (entry_overlaps_some(first.last(), second) || spec_outputs_overlap(first.drop_last(), second))
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 4: there is free capacity
// ---------------------------------------------------------------------------------------------------------------------

/// An operation, the files that it reads and the files that it may write.
pub struct OperationFiles {
    pub name: Name,
    /// The paths that the operation reads: `inputs` in the operation file. The type is the same as for `outputs`. The
    /// kind of an entry does not matter, because a file and a path below it count as the same place.
    pub inputs: Seq<AllowedOutput>,
    /// The paths that the operation may write: `outputs` in the operation file.
    pub outputs: Seq<AllowedOutput>,
}

/// One of these operations may write a path that the other one may write or reads. The two must not both hold their
/// files.
///
/// Decision 0010: "their `outputs` overlap, or the `inputs` of one overlap with the `outputs` of the other. Two
/// operations that only read the same file do not conflict".
///
/// It does not matter which operation starts first: `conflict_is_the_same_in_both_orders` proves it.
pub open spec fn operations_conflict(first: OperationFiles, second: OperationFiles) -> bool {
    // Both may write it.
    ||| spec_outputs_overlap(first.outputs, second.outputs)
    // The first one reads it, and the second one may write it.
    ||| spec_outputs_overlap(first.inputs, second.outputs)
    // The first one may write it, and the second one reads it.
    ||| spec_outputs_overlap(first.outputs, second.inputs)
}

/// No other operation in the list of holders conflicts with this operation.
///
/// Decision 0010: "A second attempt does not wait for its own files". The operation still holds them then, so without
/// this rule it could never start again. The check knows it by its name, which is unique in an accepted plan.
pub open spec fn no_other_holder_conflicts(operation: OperationFiles, holders: Seq<OperationFiles>) -> bool
    decreases holders.len(),
{
    holders.len() == 0 || {
        &&& {
            ||| holders.last().name == operation.name
            ||| !operations_conflict(operation, holders.last())
        }
        &&& no_other_holder_conflicts(operation, holders.drop_last())
    }
}

/// The fact "Free capacity", for one operation that wants to start a session.
///
/// Proposal 0011, "What is proved": it "is true exactly when fewer sessions run than the limit, and no operation that
/// holds files can write a file that this one can write". Decision 0010 makes the second part wider: an operation also
/// waits for a holder that may write a file that this one reads, and for a holder that reads a file that this one may
/// write.
///
/// With a limit of 0 it is never true. The driver stops with an error at such a limit (decision 0010).
pub open spec fn spec_free_capacity(
    operation: OperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
) -> bool {
    // Section 3: "At most this many worker and reviewer sessions run at once". The new session is one more.
    &&& running_sessions < session_limit
    // Section 2: "While it holds them, no operation starts whose `outputs` can contain the same file". Decision 0010
    // adds the inputs, both ways.
    &&& no_other_holder_conflicts(operation, holders)
}

// ---------------------------------------------------------------------------------------------------------------------
// The overlap misses no conflict
// ---------------------------------------------------------------------------------------------------------------------

/// When some path is allowed by both lists, they overlap.
proof fn each_shared_path_is_an_overlap(path: Path, first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    requires
        spec_path_allowed(path, first),
        spec_path_allowed(path, second),
    ensures
        spec_outputs_overlap(first, second),
{
    assert(path.subrange(0, path.len() as int) =~= path);
    each_path_below_another_is_an_overlap(path, path, first, second);
}

/// When a path that one list allows is the start of a path that the other list allows, they overlap.
proof fn each_path_below_another_is_an_overlap(
    first_path: Path,
    second_path: Path,
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
)
    requires
        spec_path_allowed(first_path, first),
        spec_path_allowed(second_path, second),
        is_start_of(first_path, second_path) || is_start_of(second_path, first_path),
    ensures
        spec_outputs_overlap(first, second),
{
    let i = entry_that_allows(first_path, first);
    let j = entry_that_allows(second_path, second);
    let longer = if first_path.len() <= second_path.len() { second_path } else { first_path };
    let a = parts_of(first[i]);
    let b = parts_of(second[j]);
    // Both entries are a start of the longer path, so the shorter entry is a start of the other one.
    assert(longer.subrange(0, first_path.len() as int) =~= first_path);
    assert(longer.subrange(0, second_path.len() as int) =~= second_path);
    assert(longer.subrange(0, a.len() as int) =~= first_path.subrange(0, a.len() as int));
    assert(longer.subrange(0, b.len() as int) =~= second_path.subrange(0, b.len() as int));
    if a.len() <= b.len() {
        assert(b.subrange(0, a.len() as int) =~= longer.subrange(0, a.len() as int));
    } else {
        assert(a.subrange(0, b.len() as int) =~= longer.subrange(0, b.len() as int));
    }
    two_entries_that_overlap_are_found(first, i, second, j);
}

/// Gives the position of an entry that allows the path. Its parts are the start of the path.
proof fn entry_that_allows(path: Path, outputs: Seq<AllowedOutput>) -> (i: int)
    requires
        spec_path_allowed(path, outputs),
    ensures
        0 <= i < outputs.len(),
        is_start_of(parts_of(outputs[i]), path),
    decreases outputs.len(),
{
    assert(path.subrange(0, path.len() as int) =~= path);
    if is_start_of(parts_of(outputs.last()), path) {
        outputs.len() - 1
    } else {
        entry_that_allows(path, outputs.drop_last())
    }
}

proof fn two_entries_that_overlap_are_found(first: Seq<AllowedOutput>, i: int, second: Seq<AllowedOutput>, j: int)
    requires
        0 <= i < first.len(),
        0 <= j < second.len(),
        entries_overlap(first[i], second[j]),
    ensures
        spec_outputs_overlap(first, second),
    decreases first.len(),
{
    if i == first.len() - 1 {
        entry_that_overlaps_is_found(first[i], second, j);
    } else {
        two_entries_that_overlap_are_found(first.drop_last(), i, second, j);
    }
}

proof fn entry_that_overlaps_is_found(entry: AllowedOutput, outputs: Seq<AllowedOutput>, j: int)
    requires
        0 <= j < outputs.len(),
        entries_overlap(entry, outputs[j]),
    ensures
        entry_overlaps_some(entry, outputs),
    decreases outputs.len(),
{
    if j < outputs.len() - 1 {
        entry_that_overlaps_is_found(entry, outputs.drop_last(), j);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The order of two operations does not matter
// ---------------------------------------------------------------------------------------------------------------------

/// Two operations conflict in one order exactly when they conflict in the other order.
proof fn conflict_is_the_same_in_both_orders(first: OperationFiles, second: OperationFiles)
    ensures
        operations_conflict(first, second) == operations_conflict(second, first),
{
    overlap_is_the_same_in_both_orders(first.outputs, second.outputs);
    overlap_is_the_same_in_both_orders(first.inputs, second.outputs);
    overlap_is_the_same_in_both_orders(first.outputs, second.inputs);
}

proof fn overlap_is_the_same_in_both_orders(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    ensures
        spec_outputs_overlap(first, second) == spec_outputs_overlap(second, first),
{
    if spec_outputs_overlap(first, second) {
        overlap_holds_in_the_other_order(first, second);
    }
    if spec_outputs_overlap(second, first) {
        overlap_holds_in_the_other_order(second, first);
    }
}

proof fn overlap_holds_in_the_other_order(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>)
    requires
        spec_outputs_overlap(first, second),
    ensures
        spec_outputs_overlap(second, first),
{
    let i = first_entry_that_overlaps(first, second);
    let j = second_entry_that_overlaps(first[i], second);
    two_entries_that_overlap_are_found(second, j, first, i);
}

/// Gives the position of an entry of the first list that overlaps with the second list.
proof fn first_entry_that_overlaps(first: Seq<AllowedOutput>, second: Seq<AllowedOutput>) -> (i: int)
    requires
        spec_outputs_overlap(first, second),
    ensures
        0 <= i < first.len(),
        entry_overlaps_some(first[i], second),
    decreases first.len(),
{
    if entry_overlaps_some(first.last(), second) {
        first.len() - 1
    } else {
        first_entry_that_overlaps(first.drop_last(), second)
    }
}

/// Gives the position of an entry of the list that overlaps with this entry.
proof fn second_entry_that_overlaps(entry: AllowedOutput, outputs: Seq<AllowedOutput>) -> (j: int)
    requires
        entry_overlaps_some(entry, outputs),
    ensures
        0 <= j < outputs.len(),
        entries_overlap(entry, outputs[j]),
    decreases outputs.len(),
{
    if entries_overlap(entry, outputs.last()) {
        outputs.len() - 1
    } else {
        second_entry_that_overlaps(entry, outputs.drop_last())
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// An accepted plan has no cycle, and it never stops for no reason
// ---------------------------------------------------------------------------------------------------------------------

/// An accepted plan has no cycle: every choice of names that holds an operation of the plan holds one with no
/// predecessor in that choice. The operations of a cycle would be a choice in which each one has a predecessor.
proof fn accepted_plan_has_no_cycle(plan: Seq<PlannedOperation>)
    requires
        spec_plan_accepted(plan),
    ensures
        forall|chosen: ISet<Name>, i: int|
            0 <= i < plan.len() && #[trigger] chosen.contains(plan[i].name) ==> exists|j: int|
                0 <= j < plan.len() && #[trigger] chosen.contains(plan[j].name) && forall|k: int|
                    0 <= k < plan[j].predecessors.len() ==> !chosen.contains(#[trigger] plan[j].predecessors[k]),
{
    assert forall|chosen: ISet<Name>, i: int| 0 <= i < plan.len() && #[trigger] chosen.contains(plan[i].name) implies
        exists|j: int|
            0 <= j < plan.len() && #[trigger] chosen.contains(plan[j].name) && forall|k: int|
                0 <= k < plan[j].predecessors.len() ==> !chosen.contains(#[trigger] plan[j].predecessors[k]) by {
        let j = first_chosen_operation(plan, chosen, i);
        assert(chosen.contains(plan[j].name));
    }
}

/// Gives the position of the first chosen operation. Its predecessors come before it, so none of them is chosen.
proof fn first_chosen_operation(plan: Seq<PlannedOperation>, chosen: ISet<Name>, i: int) -> (j: int)
    requires
        spec_plan_accepted(plan),
        0 <= i < plan.len(),
        chosen.contains(plan[i].name),
    ensures
        0 <= j < plan.len(),
        chosen.contains(plan[j].name),
        forall|k: int|
            0 <= k < plan[j].predecessors.len() ==> !chosen.contains(#[trigger] plan[j].predecessors[k]),
    decreases plan.len(),
{
    let rest = plan.drop_last();
    if exists|e: int| 0 <= e < rest.len() && chosen.contains(#[trigger] rest[e].name) {
        let e = choose|e: int| 0 <= e < rest.len() && chosen.contains(#[trigger] rest[e].name);
        first_chosen_operation(rest, chosen, e)
    } else {
        let last = plan.last();
        assert forall|k: int| 0 <= k < last.predecessors.len() implies !chosen.contains(
            #[trigger] last.predecessors[k],
        ) by {
            let e = position_of_name(last.predecessors, k, rest);
            assert(!chosen.contains(rest[e].name));
        }
        if i < rest.len() {
            assert(rest[i] == plan[i]);
        }
        plan.len() - 1
    }
}

/// In an accepted plan, when nothing runs and nothing is held, some unfinished operation may start: it is Planned or
/// Ready, all its predecessors are finished, and there is free capacity for it, whatever its inputs and outputs are.
///
/// Proposal 0011, "What is proved": "In an accepted plan, when nothing runs and nothing is held, some unfinished
/// operation may start". Decision 0010: "The promise that the plan never gets stuck needs conditions". The claim of the
/// proposal lacks these:
///
/// - Some operation is neither finished nor Cancelled. Otherwise there is nothing left to start.
/// - Every operation is finished, Cancelled, Planned or Ready. A Blocked one waits for an answer, so it cannot start. A
///   Running or Gating one, and one that is Done without a merge, still holds its files, so with nothing held there is
///   none.
/// - An operation with a Cancelled predecessor is finished or Cancelled. A Cancelled operation never finishes, so any
///   other operation behind it would wait forever. The driver makes this true, because a cancel goes downstream.
/// - The limit is at least 1. With a limit of 0 there is never free capacity.
///
/// Each operation has exactly one status. The driver gives the statuses so.
///
/// `inputs_of` and `outputs_of` give the files for each name. The proof holds for all such functions. The position `s`
/// is the status of the operation at position `i`.
proof fn accepted_plan_with_nothing_held_has_an_operation_that_may_start(
    plan: Seq<PlannedOperation>,
    statuses: Seq<OperationStatus>,
    inputs_of: spec_fn(Name) -> Seq<AllowedOutput>,
    outputs_of: spec_fn(Name) -> Seq<AllowedOutput>,
    running_sessions: u32,
    session_limit: u32,
    holders: Seq<OperationFiles>,
)
    requires
        spec_plan_accepted(plan),
        // Exactly one status for each operation: at least one, and no two with the same name.
        forall|i: int| 0 <= i < plan.len() ==> has_status(#[trigger] plan[i].name, statuses),
        forall|s: int, t: int|
            0 <= s < t < statuses.len() ==> (#[trigger] statuses[s]).name != (#[trigger] statuses[t]).name,
        // Every operation of the plan is finished, Cancelled, Planned or Ready.
        forall|s: int|
            0 <= s < statuses.len() && has_operation((#[trigger] statuses[s]).name, plan) ==> {
                ||| is_finished(statuses[s])
                ||| statuses[s].state == OperationState::Cancelled
                ||| statuses[s].state == OperationState::Planned
                ||| statuses[s].state == OperationState::Ready
            },
        // Every operation with a Cancelled predecessor is finished or Cancelled. The position `s` is the status of the
        // operation, and `t` is the status of its predecessor.
        forall|i: int, k: int, s: int, t: int|
            {
                &&& 0 <= i < plan.len()
                &&& 0 <= k < plan[i].predecessors.len()
                &&& 0 <= s < statuses.len()
                &&& 0 <= t < statuses.len()
                &&& (#[trigger] statuses[s]).name == plan[i].name
                &&& (#[trigger] statuses[t]).name == #[trigger] plan[i].predecessors[k]
                &&& statuses[t].state == OperationState::Cancelled
            } ==> is_finished(statuses[s]) || statuses[s].state == OperationState::Cancelled,
        // Some operation of the plan is neither finished nor Cancelled.
        exists|s: int|
            {
                &&& 0 <= s < statuses.len()
                &&& has_operation((#[trigger] statuses[s]).name, plan)
                &&& !is_finished(statuses[s])
                &&& statuses[s].state != OperationState::Cancelled
            },
        // Nothing is held, nothing runs, and at least one session may run.
        holders.len() == 0,
        running_sessions == 0,
        session_limit >= 1,
    ensures
        exists|i: int, s: int|
            {
                &&& 0 <= i < plan.len()
                &&& 0 <= s < statuses.len()
                &&& (#[trigger] plan[i]).name == (#[trigger] statuses[s]).name
                &&& statuses[s].state == OperationState::Planned || statuses[s].state == OperationState::Ready
                &&& spec_predecessors_done(plan[i].predecessors, statuses)
                &&& spec_free_capacity(
                    OperationFiles {
                        name: plan[i].name,
                        inputs: inputs_of(plan[i].name),
                        outputs: outputs_of(plan[i].name),
                    },
                    running_sessions,
                    session_limit,
                    holders,
                )
            },
{
    let is_left = |status: OperationStatus| !is_finished(status) && status.state != OperationState::Cancelled;
    let u = choose|s: int|
        0 <= s < statuses.len() && has_operation((#[trigger] statuses[s]).name, plan) && is_left(statuses[s]);
    let left = ISet::new(
        |name: Name|
            exists|s: int| 0 <= s < statuses.len() && (#[trigger] statuses[s]).name == name && is_left(statuses[s]),
    );
    let i = position_of_operation(statuses[u].name, plan);
    assert(left.contains(plan[i].name));
    // The first operation that is left. None of its predecessors is left.
    let j = first_chosen_operation(plan, left, i);
    let s = choose|s: int|
        0 <= s < statuses.len() && (#[trigger] statuses[s]).name == plan[j].name && is_left(statuses[s]);
    let predecessors = plan[j].predecessors;
    predecessors_of_accepted_plan_are_known(plan, j);
    assert forall|k: int| 0 <= k < predecessors.len() implies has_status(#[trigger] predecessors[k], statuses)
        && each_status_is_finished(predecessors[k], statuses) by {
        let e = position_of_name(predecessors, k, plan);
        assert(has_status(plan[e].name, statuses));
        assert(!left.contains(predecessors[k]));
        // A predecessor that is not left is finished or Cancelled. Cancelled is not possible, because this operation is
        // left.
        assert forall|t: int| 0 <= t < statuses.len() && (#[trigger] statuses[t]).name == predecessors[k] implies
            is_finished(statuses[t]) by {
            assert(!is_left(statuses[t]));
            assert(statuses[s].name == plan[j].name);
            assert(statuses[t].name == plan[j].predecessors[k]);
        }
        finished_when_no_status_is_unfinished(predecessors[k], statuses);
    }
    predecessors_done_when_each_is(predecessors, statuses);
    operation_at_position_is_found(plan, j);
    assert(plan[j].name == statuses[s].name);
}

/// A plan with unique names, known predecessors and no cycle has an order that is accepted.
///
/// The order holds the same operations: it has the same length, and an operation is in it exactly when it is in the
/// plan. The names are unique, so none is there twice. So the check, after a correct sort, refuses no plan that the
/// proposal accepts.
proof fn plan_without_cycle_has_an_accepted_order(plan: Seq<PlannedOperation>) -> (order: Seq<PlannedOperation>)
    requires
        // Each name is unique.
        forall|i: int, j: int| 0 <= i < j < plan.len() ==> (#[trigger] plan[i]).name != (#[trigger] plan[j]).name,
        // Each predecessor is in the plan.
        forall|i: int| 0 <= i < plan.len() ==> each_name_is_in((#[trigger] plan[i]).predecessors, plan),
        // There is no cycle, as in `accepted_plan_has_no_cycle`.
        forall|chosen: ISet<Name>, i: int|
            0 <= i < plan.len() && #[trigger] chosen.contains(plan[i].name) ==> exists|j: int|
                0 <= j < plan.len() && #[trigger] chosen.contains(plan[j].name) && forall|k: int|
                    0 <= k < plan[j].predecessors.len() ==> !chosen.contains(#[trigger] plan[j].predecessors[k]),
    ensures
        spec_plan_accepted(order),
        order.len() == plan.len(),
        forall|operation: PlannedOperation| #[trigger] order.contains(operation) <==> plan.contains(operation),
{
    order_with_the_rest(plan, seq![], plan)
}

/// Adds the operations that are left to an order that is accepted, one at a time.
proof fn order_with_the_rest(
    plan: Seq<PlannedOperation>,
    sorted: Seq<PlannedOperation>,
    left: Seq<PlannedOperation>,
) -> (order: Seq<PlannedOperation>)
    requires
        forall|i: int, j: int| 0 <= i < j < plan.len() ==> (#[trigger] plan[i]).name != (#[trigger] plan[j]).name,
        forall|i: int| 0 <= i < plan.len() ==> each_name_is_in((#[trigger] plan[i]).predecessors, plan),
        forall|chosen: ISet<Name>, i: int|
            0 <= i < plan.len() && #[trigger] chosen.contains(plan[i].name) ==> exists|j: int|
                0 <= j < plan.len() && #[trigger] chosen.contains(plan[j].name) && forall|k: int|
                    0 <= k < plan[j].predecessors.len() ==> !chosen.contains(#[trigger] plan[j].predecessors[k]),
        spec_plan_accepted(sorted),
        sorted.len() + left.len() == plan.len(),
        forall|operation: PlannedOperation| #[trigger]
            plan.contains(operation) <==> sorted.contains(operation) || left.contains(operation),
        forall|i: int, j: int| 0 <= i < j < left.len() ==> (#[trigger] left[i]).name != (#[trigger] left[j]).name,
        forall|i: int| 0 <= i < left.len() ==> !has_operation((#[trigger] left[i]).name, sorted),
    ensures
        spec_plan_accepted(order),
        order.len() == plan.len(),
        forall|operation: PlannedOperation| #[trigger] order.contains(operation) <==> plan.contains(operation),
    decreases left.len(),
{
    if left.len() == 0 {
        sorted
    } else {
        // Some operation that is left waits for no other one that is left.
        let names_left = ISet::new(|name: Name| has_operation(name, left));
        operation_at_position_is_found(left, 0);
        assert(left.contains(left[0]));
        assert(plan.contains(left[0]));
        let start = choose|i: int| 0 <= i < plan.len() && plan[i] == left[0];
        assert(names_left.contains(plan[start].name));
        let i = choose|j: int|
            0 <= j < plan.len() && #[trigger] names_left.contains(plan[j].name) && forall|k: int|
                0 <= k < plan[j].predecessors.len() ==> !names_left.contains(#[trigger] plan[j].predecessors[k]);
        let next = position_of_operation(plan[i].name, left);
        assert(left.contains(left[next]));
        assert(plan.contains(left[next]));
        let same = choose|j: int| 0 <= j < plan.len() && plan[j] == left[next];
        assert(same == i);
        // So all its predecessors are in the order already.
        let predecessors = plan[i].predecessors;
        assert forall|k: int| 0 <= k < predecessors.len() implies has_operation(#[trigger] predecessors[k], sorted) by {
            let e = position_of_name(predecessors, k, plan);
            assert(plan.contains(plan[e]));
            assert(!names_left.contains(predecessors[k]));
            if left.contains(plan[e]) {
                let l = choose|l: int| 0 <= l < left.len() && left[l] == plan[e];
                operation_at_position_is_found(left, l);
            }
            let l = choose|l: int| 0 <= l < sorted.len() && sorted[l] == plan[e];
            operation_at_position_is_found(sorted, l);
        }
        each_name_is_in_when_each_is(predecessors, sorted);
        let longer = sorted.push(left[next]);
        let shorter = left.remove(next);
        assert(longer.drop_last() =~= sorted);
        assert forall|operation: PlannedOperation| #[trigger]
            plan.contains(operation) <==> longer.contains(operation) || shorter.contains(operation) by {
            if sorted.contains(operation) {
                let l = choose|l: int| 0 <= l < sorted.len() && sorted[l] == operation;
                assert(longer[l] == operation);
            }
            if left.contains(operation) {
                let l = choose|l: int| 0 <= l < left.len() && left[l] == operation;
                if l == next {
                    assert(longer[sorted.len() as int] == operation);
                } else if l < next {
                    assert(shorter[l] == operation);
                } else {
                    assert(shorter[l - 1] == operation);
                }
            }
            if longer.contains(operation) {
                let l = choose|l: int| 0 <= l < longer.len() && longer[l] == operation;
                if l < sorted.len() {
                    assert(sorted[l] == operation);
                }
            }
            if shorter.contains(operation) {
                let l = choose|l: int| 0 <= l < shorter.len() && shorter[l] == operation;
                assert(left[if l < next { l } else { l + 1 }] == operation);
            }
        }
        order_with_the_rest(plan, longer, shorter)
    }
}

/// Gives the position of an operation with this name.
proof fn position_of_operation(name: Name, operations: Seq<PlannedOperation>) -> (i: int)
    requires
        has_operation(name, operations),
    ensures
        0 <= i < operations.len(),
        operations[i].name == name,
    decreases operations.len(),
{
    if operations.last().name == name {
        operations.len() - 1
    } else {
        position_of_operation(name, operations.drop_last())
    }
}

/// Gives the position of the operation that the name at position `k` names.
proof fn position_of_name(names: Seq<Name>, k: int, operations: Seq<PlannedOperation>) -> (i: int)
    requires
        each_name_is_in(names, operations),
        0 <= k < names.len(),
    ensures
        0 <= i < operations.len(),
        operations[i].name == names[k],
    decreases names.len(),
{
    if k == names.len() - 1 {
        position_of_operation(names[k], operations)
    } else {
        position_of_name(names.drop_last(), k, operations)
    }
}

proof fn operation_at_position_is_found(operations: Seq<PlannedOperation>, i: int)
    requires
        0 <= i < operations.len(),
    ensures
        has_operation(operations[i].name, operations),
    decreases operations.len(),
{
    if i < operations.len() - 1 {
        operation_at_position_is_found(operations.drop_last(), i);
    }
}

proof fn each_name_is_in_when_each_is(names: Seq<Name>, operations: Seq<PlannedOperation>)
    requires
        forall|k: int| 0 <= k < names.len() ==> has_operation(#[trigger] names[k], operations),
    ensures
        each_name_is_in(names, operations),
    decreases names.len(),
{
    if names.len() > 0 {
        assert(has_operation(names[names.len() - 1], operations));
        assert forall|k: int| 0 <= k < names.drop_last().len() implies has_operation(
            #[trigger] names.drop_last()[k],
            operations,
        ) by {
            assert(has_operation(names[k], operations));
        }
        each_name_is_in_when_each_is(names.drop_last(), operations);
    }
}

/// Each predecessor of the operation at position `i` is in the plan.
proof fn predecessors_of_accepted_plan_are_known(plan: Seq<PlannedOperation>, i: int)
    requires
        spec_plan_accepted(plan),
        0 <= i < plan.len(),
    ensures
        each_name_is_in(plan[i].predecessors, plan),
    decreases plan.len(),
{
    let rest = plan.drop_last();
    if i < plan.len() - 1 {
        predecessors_of_accepted_plan_are_known(rest, i);
    }
    let names = plan[i].predecessors;
    assert forall|k: int| 0 <= k < names.len() implies has_operation(#[trigger] names[k], plan) by {
        let e = position_of_name(names, k, rest);
        assert(rest[e] == plan[e]);
        operation_at_position_is_found(plan, e);
    }
    each_name_is_in_when_each_is(names, plan);
}

proof fn finished_when_no_status_is_unfinished(name: Name, statuses: Seq<OperationStatus>)
    requires
        forall|s: int|
            0 <= s < statuses.len() && (#[trigger] statuses[s]).name == name ==> is_finished(statuses[s]),
    ensures
        each_status_is_finished(name, statuses),
    decreases statuses.len(),
{
    if statuses.len() > 0 {
        let rest = statuses.drop_last();
        assert(statuses[statuses.len() - 1] == statuses.last());
        assert forall|s: int| 0 <= s < rest.len() && (#[trigger] rest[s]).name == name implies is_finished(rest[s]) by {
            assert(rest[s] == statuses[s]);
        }
        finished_when_no_status_is_unfinished(name, rest);
    }
}

proof fn predecessors_done_when_each_is(predecessors: Seq<Name>, statuses: Seq<OperationStatus>)
    requires
        forall|k: int|
            0 <= k < predecessors.len() ==> has_status(#[trigger] predecessors[k], statuses)
                && each_status_is_finished(predecessors[k], statuses),
    ensures
        spec_predecessors_done(predecessors, statuses),
    decreases predecessors.len(),
{
    if predecessors.len() > 0 {
        let rest = predecessors.drop_last();
        assert(predecessors[predecessors.len() - 1] == predecessors.last());
        assert forall|k: int| 0 <= k < rest.len() implies has_status(#[trigger] rest[k], statuses)
            && each_status_is_finished(rest[k], statuses) by {
            assert(rest[k] == predecessors[k]);
        }
        predecessors_done_when_each_is(rest, statuses);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: the plan is accepted
// ---------------------------------------------------------------------------------------------------------------------

// Proposal 0011, "What is proved": "exactly when". No operation breaks a rule.
proof fn golden_empty_plan_is_accepted() {
    assert(spec_plan_accepted(seq![])) by (compute);
}

// Proposal 0011, "What is proved": "A plan is accepted exactly when". No rule is broken.
proof fn golden_one_operation_without_predecessors_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". `c` waits for `b`, and `b` waits for `a`.
proof fn golden_chain_of_three_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] },
    ])) by (compute);
}

// Decision 0010: "The driver finds the order, and the proved check only confirms it". An unsorted plan is refused. Here
// each operation comes before its predecessor.
proof fn golden_chain_in_reverse_order_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
    ])) by (compute);
}

// Decision 0010: "The driver finds the order, and the proved check only confirms it". An unsorted plan is refused. Only
// `c` comes before its predecessor `b`.
proof fn golden_chain_with_last_two_swapped_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". Two ways lead from `d` to `a`, and none leads back.
proof fn golden_diamond_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'd'], predecessors: seq![seq![b'b'], seq![b'c']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". The operations `b` and `c` do not wait for each other, so both
// orders are right.
proof fn golden_diamond_with_middle_swapped_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'd'], predecessors: seq![seq![b'b'], seq![b'c']] },
    ])) by (compute);
}

// Decision 0010: "The driver finds the order, and the proved check only confirms it". An unsorted plan is refused. This
// is the diamond from its end to its start.
proof fn golden_diamond_in_reverse_order_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'd'], predecessors: seq![seq![b'b'], seq![b'c']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
    ])) by (compute);
}

// Decision 0010: "The driver finds the order, and the proved check only confirms it". An unsorted plan is refused. The
// operation `d` comes after `b` and before `c`.
proof fn golden_diamond_with_one_predecessor_too_late_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'd'], predecessors: seq![seq![b'b'], seq![b'c']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". No operation has to be connected to the others.
proof fn golden_two_separate_operations_are_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "exactly when". Decision 0010: "Naming the same predecessor twice is harmless".
proof fn golden_predecessor_named_twice_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a'], seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "exactly when". No rule forbids an empty name here. The driver refuses it.
proof fn golden_empty_name_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each name is unique". Both operations have the name `a`.
proof fn golden_name_used_twice_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each name is unique". The two are not next to each other.
proof fn golden_name_used_twice_with_one_between_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![] },
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each name is unique". The last operation is right, and the two before it have one
// name.
proof fn golden_name_used_twice_before_last_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each name is unique". The names `a` and `ab` are different.
proof fn golden_name_that_starts_with_other_name_is_accepted() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'a', b'b'], predecessors: seq![seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each name is unique". The names are compared as bytes, so `a` and `A` are
// different.
proof fn golden_names_in_other_case_are_different() {
    assert(spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'A'], predecessors: seq![] },
    ])) by (compute);
}

// Proposal 0011, section 1: the driver stops "when the plan names an unknown operation".
proof fn golden_unknown_predecessor_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![seq![b'b']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor exists". The operation `x` is not in the plan. It is named first.
proof fn golden_unknown_predecessor_beside_known_one_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'x'], seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor exists". The operation `x` is not in the plan. It is named last.
proof fn golden_unknown_predecessor_after_known_one_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a'], seq![b'x']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". The operation waits for itself.
proof fn golden_cycle_of_one_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". The operations `a` and `b` wait for each other.
proof fn golden_cycle_of_two_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![seq![b'b']] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". `a` waits for `c`, `c` waits for `b`, and `b` waits for `a`.
proof fn golden_cycle_of_three_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![seq![b'c']] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". The operations `a` and `d` are in no cycle.
proof fn golden_cycle_beside_good_operations_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'a'], predecessors: seq![] },
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a'], seq![b'c']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] },
        PlannedOperation { name: seq![b'd'], predecessors: seq![seq![b'a']] },
    ])) by (compute);
}

// Proposal 0011, "What is proved": "there is no cycle". The operation `a` waits for a cycle that it is not in.
proof fn golden_operation_behind_cycle_is_not_accepted() {
    assert(!spec_plan_accepted(seq![
        PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'c']] },
        PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] },
        PlannedOperation { name: seq![b'a'], predecessors: seq![seq![b'b']] },
    ])) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: all predecessors are Done
// ---------------------------------------------------------------------------------------------------------------------

// Proposal 0011, "What is proved": "each predecessor is Done". There is none.
proof fn golden_no_predecessors_are_done() {
    assert(spec_predecessors_done(
        seq![],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Planned, commit_in_base: false },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**".
proof fn golden_done_and_merged_predecessor_is_done() {
    assert(spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done alone is not enough".
proof fn golden_done_predecessor_that_is_not_merged_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: false },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". Decision 0010: "A reopened predecessor is
// no longer finished". It was merged and then reopened, so it is Planned again.
proof fn golden_reopened_predecessor_with_merged_commit_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Planned, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". A Cancelled operation never becomes Done.
// Decision 0010: the driver cancels the operations that wait for it too.
proof fn golden_cancelled_predecessor_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Cancelled, commit_in_base: false },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". Cancelled is not Done, also with a merged
// commit.
proof fn golden_cancelled_predecessor_with_merged_commit_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Cancelled, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". The operation was reopened, and its redo
// is not finished.
proof fn golden_ready_predecessor_with_merged_commit_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Ready, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". The operation was reopened, and its redo
// is not finished.
proof fn golden_running_predecessor_with_merged_commit_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Running, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". The operation was reopened, and its redo
// is not finished.
proof fn golden_gating_predecessor_with_merged_commit_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Gating, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, section 1: "Done **and its commit is in the base branch**". The operation was reopened, and its redo
// is not finished.
proof fn golden_blocked_predecessor_with_merged_commit_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Blocked, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor".
proof fn golden_two_finished_predecessors_are_done() {
    assert(spec_predecessors_done(
        seq![seq![b'a'], seq![b'b']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true },
            OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor". Only the second is finished.
proof fn golden_first_of_two_predecessors_unfinished_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a'], seq![b'b']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Running, commit_in_base: false },
            OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor". Only the first is finished.
proof fn golden_second_of_two_predecessors_unfinished_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a'], seq![b'b']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true },
            OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: false },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor". The operation `b` is not one.
proof fn golden_unfinished_operation_that_is_no_predecessor_does_not_matter() {
    assert(spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true },
            OperationStatus { name: seq![b'b'], state: OperationState::Running, commit_in_base: false },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor". Decision 0010: "Naming the same predecessor twice is harmless".
proof fn golden_finished_predecessor_named_twice_is_done() {
    assert(spec_predecessors_done(
        seq![seq![b'a'], seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor is Done". Decision 0010: "A predecessor whose state is unclear
// counts as not finished". Nothing says that `a` is Done.
proof fn golden_predecessor_without_status_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor is Done". Decision 0010: "A predecessor whose state is unclear
// counts as not finished". One of the two statuses says that `a` is not Done.
proof fn golden_predecessor_with_two_different_statuses_is_not_done() {
    assert(!spec_predecessors_done(
        seq![seq![b'a']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Running, commit_in_base: false },
            OperationStatus { name: seq![b'a'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "each predecessor". The operation waits for `b`. It does not name `a`, for which `b`
// waited. The driver reopens `b` together with `a`, so it does not give these statuses.
proof fn golden_reopened_predecessor_of_predecessor_does_not_matter() {
    assert(spec_predecessors_done(
        seq![seq![b'b']],
        seq![
            OperationStatus { name: seq![b'a'], state: OperationState::Planned, commit_in_base: true },
            OperationStatus { name: seq![b'b'], state: OperationState::Done, commit_in_base: true },
        ],
    )) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: the outputs overlap
// ---------------------------------------------------------------------------------------------------------------------

// In the comments, a final `/` marks a directory entry.

// Proposal 0011, section 2: "can contain the same file". Both list `a/b`.
proof fn golden_same_file_overlaps() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a'], seq![b'b']])],
        seq![AllowedOutput::File(seq![seq![b'a'], seq![b'b']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The files are `a/b` and `a/c`.
proof fn golden_different_files_do_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a'], seq![b'b']])],
        seq![AllowedOutput::File(seq![seq![b'a'], seq![b'c']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one operation holds `driver/`, and another one lists `driver/src/gates.rs`". Here: `d/`
// and `d/s/g`.
proof fn golden_directory_overlaps_with_file_deep_inside() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
        seq![AllowedOutput::File(seq![seq![b'd'], seq![b's'], seq![b'g']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one operation holds `driver/`, and another one lists `driver/src/gates.rs`". The same case
// in the other order.
proof fn golden_file_overlaps_with_directory_around_it() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'd'], seq![b's'], seq![b'g']])],
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The entries are `d/` and `e/g`.
proof fn golden_file_beside_directory_does_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
        seq![AllowedOutput::File(seq![seq![b'e'], seq![b'g']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The same case in the other order.
proof fn golden_directory_beside_file_does_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'e'], seq![b'g']])],
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". Both list `d/`.
proof fn golden_same_directory_overlaps() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The entries are `d/` and `d/s/`.
proof fn golden_directory_overlaps_with_directory_inside() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
        seq![AllowedOutput::Directory(seq![seq![b'd'], seq![b's']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The same case in the other order.
proof fn golden_directory_overlaps_with_directory_around_it() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd'], seq![b's']])],
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The entries are `d/s/` and `d/t/`.
proof fn golden_directories_side_by_side_do_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd'], seq![b's']])],
        seq![AllowedOutput::Directory(seq![seq![b'd'], seq![b't']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one of your two merges would conflict". Decision 0010: "A file and a path below it count
// as the same place". The entries are `a` and `a/b`.
proof fn golden_file_overlaps_with_file_below_it() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']])],
        seq![AllowedOutput::File(seq![seq![b'a'], seq![b'b']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one of your two merges would conflict". Decision 0010: "A file and a path below it count
// as the same place". The same case in the other order.
proof fn golden_file_below_other_file_overlaps_with_it() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a'], seq![b'b']])],
        seq![AllowedOutput::File(seq![seq![b'a']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one of your two merges would conflict". Decision 0010: "A file and a path below it count
// as the same place". The entries are `a` and `a/`.
proof fn golden_file_overlaps_with_directory_of_same_path() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']])],
        seq![AllowedOutput::Directory(seq![seq![b'a']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one of your two merges would conflict". Decision 0010: "A file and a path below it count
// as the same place". The same case in the other order.
proof fn golden_directory_overlaps_with_file_of_same_path() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'a']])],
        seq![AllowedOutput::File(seq![seq![b'a']])],
    )) by (compute);
}

// Proposal 0011, section 2: "one of your two merges would conflict". Decision 0010: "A file and a path below it count
// as the same place". The entries are `a` and `a/b/`.
proof fn golden_file_overlaps_with_directory_below_it() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']])],
        seq![AllowedOutput::Directory(seq![seq![b'a'], seq![b'b']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". Whole parts are compared: the entries are `driver/` and
// `driver-old/`.
proof fn golden_directory_with_same_first_letters_does_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r', b'-', b'o', b'l', b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The same case in the other order.
proof fn golden_directory_with_shorter_name_does_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r', b'-', b'o', b'l', b'd']])],
        seq![AllowedOutput::Directory(seq![seq![b'd', b'r', b'i', b'v', b'e', b'r']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The entries are `d/` and `e/d`. Only the start of a path
// counts.
proof fn golden_same_name_deeper_in_path_does_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
        seq![AllowedOutput::File(seq![seq![b'e'], seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". Decision 0010: "Two files, as in git". The names are `a` and
// `A`.
proof fn golden_files_in_other_case_do_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']])],
        seq![AllowedOutput::File(seq![seq![b'A']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". An operation with no outputs writes no file.
proof fn golden_no_outputs_do_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![],
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The same case in the other order.
proof fn golden_outputs_do_not_overlap_with_no_outputs() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
        seq![],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The first entry has no parts, so it fails closed. The driver
// refuses it before.
proof fn golden_directory_with_no_parts_overlaps() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![])],
        seq![AllowedOutput::Directory(seq![seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The same case in the other order.
proof fn golden_entry_overlaps_with_directory_with_no_parts() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'd'], seq![b's'], seq![b'g']])],
        seq![AllowedOutput::Directory(seq![])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The check does not look at whether a path is valid. Both list
// `../d/`.
proof fn golden_same_invalid_path_overlaps() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::Directory(seq![seq![b'.', b'.'], seq![b'd']])],
        seq![AllowedOutput::Directory(seq![seq![b'.', b'.'], seq![b'd']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". Only the first entry of each list, `a`, is shared.
proof fn golden_overlap_of_first_entries_is_found() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::File(seq![seq![b'b']])],
        seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::File(seq![seq![b'c']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The shared file `a` is first in one list and last in the
// other.
proof fn golden_overlap_of_first_and_last_entry_is_found() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::File(seq![seq![b'b']])],
        seq![AllowedOutput::File(seq![seq![b'c']]), AllowedOutput::File(seq![seq![b'a']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The same case in the other order.
proof fn golden_overlap_of_last_and_first_entry_is_found() {
    assert(spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'c']]), AllowedOutput::File(seq![seq![b'a']])],
        seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::File(seq![seq![b'b']])],
    )) by (compute);
}

// Proposal 0011, section 2: "can contain the same file". The lists are `a`, `d/` and `b`, `e/`.
proof fn golden_lists_with_no_shared_file_do_not_overlap() {
    assert(!spec_outputs_overlap(
        seq![AllowedOutput::File(seq![seq![b'a']]), AllowedOutput::Directory(seq![seq![b'd']])],
        seq![AllowedOutput::File(seq![seq![b'b']]), AllowedOutput::Directory(seq![seq![b'e']])],
    )) by (compute);
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases: there is free capacity
// ---------------------------------------------------------------------------------------------------------------------

// Proposal 0011, "What is proved": "fewer sessions run than the limit". Nothing runs, and nothing is held.
proof fn golden_no_session_and_no_holder_is_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![],
    )) by (compute);
}

// Proposal 0011, "What is proved": "fewer sessions run than the limit". One session runs, and the limit is 2.
proof fn golden_one_session_below_limit_is_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        1,
        2,
        seq![],
    )) by (compute);
}

// Proposal 0011, section 3: "At most this many worker and reviewer sessions run at once".
proof fn golden_sessions_at_limit_are_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        2,
        2,
        seq![],
    )) by (compute);
}

// Proposal 0011, "What is proved": "fewer sessions run than the limit". The owner made the limit lower while sessions
// ran.
proof fn golden_sessions_above_limit_are_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        3,
        2,
        seq![],
    )) by (compute);
}

// Proposal 0011, "What is proved": "fewer sessions run than the limit". No number of sessions is below 0. Decision
// 0010: "A limit of 0 sessions is a mistake in pdd.toml", so the driver stops before this check.
proof fn golden_limit_zero_is_never_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        0,
        seq![],
    )) by (compute);
}

// Proposal 0011, "What is proved": "fewer sessions run than the limit". The numbers are the largest that fit.
proof fn golden_largest_limit_is_free_just_below_it() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0xffff_fffe,
        0xffff_ffff,
        seq![],
    )) by (compute);
}

// Proposal 0011, section 2: "one operation holds `driver/`, and another one lists `driver/src/gates.rs`. The second one
// waits". No session runs.
proof fn golden_holder_of_same_file_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b's'], seq![b'g']])],
        },
        0,
        2,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
            },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "no operation that holds files can write a file that this one can write". The holder
// writes only in `e/`.
proof fn golden_holder_of_other_files_is_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        1,
        2,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "fewer sessions run than the limit". The holder writes only in `e/`, but the limit
// is reached.
proof fn golden_holder_of_other_files_at_limit_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        1,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "the `inputs` of one overlap with the `outputs` of the other". The operation reads `g`, and the holder
// may write it.
proof fn golden_read_of_held_output_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "the `inputs` of one overlap with the `outputs` of the other". The other direction: the holder reads
// `d/x`, and the operation may write it.
proof fn golden_write_of_file_that_holder_reads_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "Two operations that only read the same file do not conflict". Both read `g`.
proof fn golden_file_that_both_only_read_is_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "the `inputs` of one overlap with the `outputs` of the other". The operation reads `e/`, and the
// holder may write `e/x`.
proof fn golden_read_of_directory_above_held_file_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'e'], seq![b'x']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "the `inputs` of one overlap with the `outputs` of the other". The operation reads `e/x`, and the
// holder may write in `e/`.
proof fn golden_read_of_file_in_held_directory_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'e'], seq![b'x']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "the `inputs` of one overlap with the `outputs` of the other". The operation reads `e/x`, and the
// holder may write only `e/y`.
proof fn golden_read_of_file_beside_held_file_is_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'e'], seq![b'x']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'e'], seq![b'y']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "Its own files are free for it".
proof fn golden_own_files_are_free_for_second_attempt() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'a'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "Its own files are free for it". The operation reads and writes `g`, and it holds both.
proof fn golden_own_inputs_are_free_for_second_attempt() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']]), AllowedOutput::File(seq![seq![b'g']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'a'],
                inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'd']]), AllowedOutput::File(seq![seq![b'g']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "Its own files are free for it". Only its own hold is ignored: the operation `b` holds `d/x`.
proof fn golden_own_files_do_not_hide_other_holder() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])],
            },
            OperationFiles {
                name: seq![b'a'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
            },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "no operation that holds files can write a file that this one can write". Only the
// first holder writes in `d/`.
proof fn golden_first_of_two_holders_conflicts_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])],
            },
            OperationFiles {
                name: seq![b'c'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "no operation that holds files can write a file that this one can write". Only the
// last holder writes in `d/`.
proof fn golden_last_of_two_holders_conflicts_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'c'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'd'], seq![b'x']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "the `inputs` of one overlap with the `outputs` of the other". Only the middle holder may write `g`,
// which the operation reads.
proof fn golden_middle_of_three_holders_conflicts_is_not_free() {
    assert(!spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
            OperationFiles {
                name: seq![b'c'],
                inputs: seq![],
                outputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            },
            OperationFiles {
                name: seq![b'f'],
                inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
                outputs: seq![AllowedOutput::File(seq![seq![b'h']])],
            },
        ],
    )) by (compute);
}

// Decision 0010: "Two operations that only read the same file do not conflict". All read `g`, and each one writes
// another file.
proof fn golden_three_holders_without_conflict_are_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
            outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'e']])],
            },
            OperationFiles {
                name: seq![b'c'],
                inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
                outputs: seq![AllowedOutput::File(seq![seq![b'i']])],
            },
            OperationFiles {
                name: seq![b'f'],
                inputs: seq![AllowedOutput::File(seq![seq![b'g']])],
                outputs: seq![AllowedOutput::File(seq![seq![b'h']])],
            },
        ],
    )) by (compute);
}

// Proposal 0011, "What is proved": "no operation that holds files can write a file that this one can write". An
// operation with no inputs and no outputs uses no file.
proof fn golden_operation_with_no_files_is_free() {
    assert(spec_free_capacity(
        OperationFiles {
            name: seq![b'a'],
            inputs: seq![],
            outputs: seq![],
        },
        0,
        1,
        seq![
            OperationFiles {
                name: seq![b'b'],
                inputs: seq![],
                outputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
            },
        ],
    )) by (compute);
}

} // verus!
