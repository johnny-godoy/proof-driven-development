// The code that decides what may start: the check of the plan, and the facts "all predecessors Done" and "free
// capacity".
//
// The driver reads the plan, asks git and hands in plain values. Each function takes any value, so none has a
// `requires`.
//
// Each rule of the spec takes the last item off a sequence. Each loop here goes from the first item to the last, and
// its invariant says that the result so far is the rule at the first `i` items.
use vstd::prelude::*;
use crate::facts::decide::*;
use crate::facts::spec::*;
use crate::ready::spec::*;
use crate::statements::*;

verus! {

// ---------------------------------------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------------------------------------

/// One file of `plan/operations/`. See `PlannedOperation`.
pub struct ExecPlannedOperation {
    pub name: Vec<u8>,
    pub predecessors: Vec<Vec<u8>>,
}

impl View for ExecPlannedOperation {
    type V = PlannedOperation;

    open spec fn view(&self) -> PlannedOperation {
        PlannedOperation { name: self.name@, predecessors: view_each(self.predecessors@) }
    }
}

/// What the driver knows about one operation now. See `OperationStatus`.
pub struct ExecOperationStatus {
    pub name: Vec<u8>,
    pub state: OperationState,
    pub commit_in_base: bool,
}

impl View for ExecOperationStatus {
    type V = OperationStatus;

    open spec fn view(&self) -> OperationStatus {
        OperationStatus { name: self.name@, state: self.state, commit_in_base: self.commit_in_base }
    }
}

/// An operation, the files that it reads and the files that it may write. See `OperationFiles`.
pub struct ExecOperationFiles {
    pub name: Vec<u8>,
    pub inputs: Vec<ExecAllowedOutput>,
    pub outputs: Vec<ExecAllowedOutput>,
}

impl View for ExecOperationFiles {
    type V = OperationFiles;

    open spec fn view(&self) -> OperationFiles {
        OperationFiles { name: self.name@, inputs: view_each(self.inputs@), outputs: view_each(self.outputs@) }
    }
}

/// The two names have the same bytes.
fn same_name(left: &Vec<u8>, right: &Vec<u8>) -> (r: bool)
    ensures
        r == (left@ == right@),
{
    if left.len() != right.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < left.len()
        invariant
            i <= left.len() == right.len(),
            forall|k: int| 0 <= k < i ==> left@[k] == right@[k],
        decreases left.len() - i,
    {
        if left[i] != right[i] {
            return false;
        }
        i += 1;
    }
    assert(left@ =~= right@);
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 1: the plan is accepted
// ---------------------------------------------------------------------------------------------------------------------

/// One of the first `end` operations of the plan has this name.
fn name_is_earlier(name: &Vec<u8>, plan: &Vec<ExecPlannedOperation>, end: usize) -> (r: bool)
    ensures
        end <= plan.len() ==> r == has_operation(name@, view_each(plan@).take(end as int)),
{
    let ghost all = view_each(plan@);
    let mut found = false;
    let mut i: usize = 0;
    while i < end && i < plan.len()
        invariant
            all == view_each(plan@),
            i <= plan.len(),
            end <= plan.len() ==> i <= end,
            found == has_operation(name@, all.take(i as int)),
        decreases plan.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        found = found || same_name(&plan[i].name, name);
        i += 1;
    }
    found
}

/// Each of these names is the name of one of the first `end` operations of the plan.
fn names_are_earlier(names: &Vec<Vec<u8>>, plan: &Vec<ExecPlannedOperation>, end: usize) -> (r: bool)
    ensures
        end <= plan.len() ==> r == each_name_is_in(view_each(names@), view_each(plan@).take(end as int)),
{
    let ghost all = view_each(names@);
    let mut valid = true;
    let mut i: usize = 0;
    while i < names.len()
        invariant
            all == view_each(names@),
            i <= names.len(),
            end <= plan.len() ==> valid == each_name_is_in(all.take(i as int), view_each(plan@).take(end as int)),
        decreases names.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        valid = valid && name_is_earlier(&names[i], plan, end);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    valid
}

/// The plan is accepted: each name is unique, and each predecessor is the name of an earlier operation.
pub fn plan_accepted(plan: &Vec<ExecPlannedOperation>) -> (r: bool)
    ensures
        accepted_plan_has_unique_names(view_each(plan@), r),
        accepted_plan_lists_each_predecessor_earlier(view_each(plan@), r),
        refused_plan_repeats_name_or_lists_predecessor_not_earlier(view_each(plan@), r),
{
    let ghost all = view_each(plan@);
    let mut valid = true;
    let mut i: usize = 0;
    while i < plan.len()
        invariant
            all == view_each(plan@),
            i <= plan.len(),
            valid == spec_plan_accepted(all.take(i as int)),
        decreases plan.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        valid = valid
            && !name_is_earlier(&plan[i].name, plan, i)
            && names_are_earlier(&plan[i].predecessors, plan, i);
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_accepted_plan_has_unique_names(all);
        lemma_accepted_plan_lists_each_predecessor_earlier(all);
        lemma_refused_plan_repeats_name_or_lists_predecessor_not_earlier(all);
    }
    valid
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 2: all predecessors are Done
// ---------------------------------------------------------------------------------------------------------------------

/// The operation is Done and its commit is in the base branch.
fn status_is_finished(status: &ExecOperationStatus) -> (r: bool)
    ensures
        r == is_finished(status@),
{
    match status.state {
        OperationState::Done => status.commit_in_base,
        _ => false,
    }
}

/// The name has a status, and each status for it says that the operation is finished.
fn predecessor_is_finished(name: &Vec<u8>, statuses: &Vec<ExecOperationStatus>) -> (r: bool)
    ensures
        r == (has_status(name@, view_each(statuses@)) && each_status_is_finished(name@, view_each(statuses@))),
{
    let ghost all = view_each(statuses@);
    let mut known = false;
    let mut finished = true;
    let mut i: usize = 0;
    while i < statuses.len()
        invariant
            all == view_each(statuses@),
            i <= statuses.len(),
            known == has_status(name@, all.take(i as int)),
            finished == each_status_is_finished(name@, all.take(i as int)),
        decreases statuses.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        if same_name(&statuses[i].name, name) {
            known = true;
            finished = finished && status_is_finished(&statuses[i]);
        }
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    known && finished
}

/// The fact "All predecessors Done": each predecessor is Done and its commit is in the base branch.
pub fn predecessors_done(predecessors: &Vec<Vec<u8>>, statuses: &Vec<ExecOperationStatus>) -> (r: bool)
    ensures
        predecessors_are_done_only_if_each_is_done_and_merged(view_each(predecessors@), view_each(statuses@), r),
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
            view_each(predecessors@), view_each(statuses@), r,
        ),
{
    let ghost all = view_each(predecessors@);
    let mut done = true;
    let mut i: usize = 0;
    while i < predecessors.len()
        invariant
            all == view_each(predecessors@),
            i <= predecessors.len(),
            done == spec_predecessors_done(all.take(i as int), view_each(statuses@)),
        decreases predecessors.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        done = done && predecessor_is_finished(&predecessors[i], statuses);
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_predecessors_are_done_only_if_each_is_done_and_merged(all, view_each(statuses@));
        lemma_predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(all, view_each(statuses@));
    }
    done
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 3: the outputs overlap
// ---------------------------------------------------------------------------------------------------------------------

/// The parts of the entry, whether it is a file or a directory.
fn entry_parts(output: &ExecAllowedOutput) -> (r: &Vec<Vec<u8>>)
    ensures
        view_each(r@) == parts_of(output@),
{
    match output {
        ExecAllowedOutput::File(file) => file,
        ExecAllowedOutput::Directory(directory) => directory,
    }
}

/// The path has all the parts of `start` first, or the two are equal.
fn path_starts_with(path: &Vec<Vec<u8>>, start: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == is_start_of(view_each(start@), view_each(path@)),
{
    if start.len() > path.len() {
        return false;
    }
    let ghost first = view_each(path@).subrange(0, start.len() as int);
    let mut i: usize = 0;
    while i < start.len()
        invariant
            i <= start.len() <= path.len(),
            first == view_each(path@).subrange(0, start.len() as int),
            forall|k: int| 0 <= k < i ==> #[trigger] first[k] == view_each(start@)[k],
        decreases start.len() - i,
    {
        if !same_name(&path[i], &start[i]) {
            assert(first[i as int] != view_each(start@)[i as int]);
            return false;
        }
        i += 1;
    }
    assert(first =~= view_each(start@));
    true
}

/// The entry overlaps with at least one entry of the list.
fn entry_overlaps(entry: &ExecAllowedOutput, outputs: &Vec<ExecAllowedOutput>) -> (r: bool)
    ensures
        r == entry_overlaps_some(entry@, view_each(outputs@)),
{
    let ghost all = view_each(outputs@);
    let parts = entry_parts(entry);
    let mut found = false;
    let mut i: usize = 0;
    while i < outputs.len()
        invariant
            all == view_each(outputs@),
            view_each(parts@) == parts_of(entry@),
            i <= outputs.len(),
            found == entry_overlaps_some(entry@, all.take(i as int)),
        decreases outputs.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        let other = entry_parts(&outputs[i]);
        found = found || path_starts_with(other, parts) || path_starts_with(parts, other);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    found
}

/// An entry of one list equals, or is the start of, an entry of the other list.
pub fn outputs_overlap(first: &Vec<ExecAllowedOutput>, second: &Vec<ExecAllowedOutput>) -> (r: bool)
    ensures
        outputs_overlap_only_if_one_entry_starts_another(view_each(first@), view_each(second@), r),
        outputs_overlap_when_one_entry_starts_another(view_each(first@), view_each(second@), r),
        r == spec_outputs_overlap(view_each(first@), view_each(second@)),
{
    let ghost all = view_each(first@);
    let mut found = false;
    let mut i: usize = 0;
    while i < first.len()
        invariant
            all == view_each(first@),
            i <= first.len(),
            found == spec_outputs_overlap(all.take(i as int), view_each(second@)),
        decreases first.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        found = found || entry_overlaps(&first[i], second);
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_outputs_overlap_only_if_one_entry_starts_another(all, view_each(second@));
        lemma_outputs_overlap_when_one_entry_starts_another(all, view_each(second@));
    }
    found
}

// ---------------------------------------------------------------------------------------------------------------------
// Check 4: there is free capacity
// ---------------------------------------------------------------------------------------------------------------------

/// One of these operations may write a path that the other one may write or reads. The driver also uses it to say what
/// an operation waits for.
pub fn operations_conflict(first: &ExecOperationFiles, second: &ExecOperationFiles) -> (r: bool)
    ensures
        r == crate::ready::spec::operations_conflict(first@, second@),
{
    outputs_overlap(&first.outputs, &second.outputs)
        || outputs_overlap(&first.inputs, &second.outputs)
        || outputs_overlap(&first.outputs, &second.inputs)
}

/// The fact "Free capacity": fewer sessions run than the limit, and no other holder conflicts with the operation.
pub fn free_capacity(
    operation: &ExecOperationFiles,
    running_sessions: u32,
    session_limit: u32,
    holders: &Vec<ExecOperationFiles>,
) -> (r: bool)
    ensures
        nothing_starts_at_or_above_the_session_limit(
            operation@, running_sessions, session_limit, view_each(holders@), r,
        ),
        nothing_starts_that_conflicts_with_another_holder(
            operation@, running_sessions, session_limit, view_each(holders@), r,
        ),
        operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
            operation@, running_sessions, session_limit, view_each(holders@), r,
        ),
{
    let ghost all = view_each(holders@);
    let mut free = true;
    let mut i: usize = 0;
    while i < holders.len()
        invariant
            all == view_each(holders@),
            i <= holders.len(),
            free == no_other_holder_conflicts(operation@, all.take(i as int)),
        decreases holders.len() - i,
    {
        proof {
            lemma_take_one_more(all, i as int);
        }
        let holder = &holders[i];
        free = free && (same_name(&holder.name, &operation.name) || !operations_conflict(operation, holder));
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_nothing_starts_that_conflicts_with_another_holder(operation@, running_sessions, session_limit, all);
        lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
            operation@, running_sessions, session_limit, all,
        );
    }
    running_sessions < session_limit && free
}

// ---------------------------------------------------------------------------------------------------------------------
// Proofs
//
// Each function above computes the rule of the spec. The lemmas below prove that the rule meets each statement.
// ---------------------------------------------------------------------------------------------------------------------

/// The first `i + 1` items are the first `i` items and then the item at `i`.
proof fn lemma_take_one_more<T>(items: Seq<T>, i: int)
    requires
        0 <= i < items.len(),
    ensures
        items.take(i + 1).drop_last() == items.take(i),
        items.take(i + 1).last() == items[i],
{
    assert(items.take(i + 1).drop_last() =~= items.take(i));
}

/// The rule of the spec meets the statement `accepted_plan_has_unique_names`.
proof fn lemma_accepted_plan_has_unique_names(
    plan: Seq<PlannedOperation>,
)
    ensures
        accepted_plan_has_unique_names(plan, spec_plan_accepted(plan)),
    decreases plan.len(),
{
    if plan.len() >= 2 && spec_plan_accepted(plan) {
        let before = plan.drop_last();
        let last = PlannedOperation { name: plan.last().name, predecessors: seq![] };
        let other = before.drop_last().push(last);
        assert(other.drop_last() =~= before.drop_last());
        assert(other.last() == last);
        assert(spec_plan_accepted(before));
        assert(spec_plan_accepted(other));
        lemma_accepted_plan_has_unique_names(before);
        lemma_accepted_plan_has_unique_names(other);
    }
}

/// The rule of the spec meets the statement `accepted_plan_lists_each_predecessor_earlier`.
proof fn lemma_accepted_plan_lists_each_predecessor_earlier(
    plan: Seq<PlannedOperation>,
)
    ensures
        accepted_plan_lists_each_predecessor_earlier(plan, spec_plan_accepted(plan)),
    decreases plan.len(), if plan.len() > 0 { plan.last().predecessors.len() } else { 0 },
{
    reveal_with_fuel(each_name_is_in, 3);
    if plan.len() > 0 && spec_plan_accepted(plan) {
        let last = plan.last();
        let before = plan.drop_last();
        if last.predecessors.len() == 0 {
            lemma_accepted_plan_lists_each_predecessor_earlier(before);
        } else {
            let wanted = last.predecessors.last();
            assert(has_operation(wanted, before));
            let fewer = PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() };
            assert(before.push(fewer).drop_last() =~= before);
            assert(spec_plan_accepted(before.push(fewer)));
            lemma_accepted_plan_lists_each_predecessor_earlier(before.push(fewer));
            if before.last().name != wanted {
                let one = PlannedOperation { name: last.name, predecessors: seq![wanted] };
                let shorter = before.drop_last().push(one);
                assert(shorter.drop_last() =~= before.drop_last());
                assert(one.predecessors.drop_last() =~= seq![]);
                assert(each_name_is_in(one.predecessors, before.drop_last()));
                assert(spec_plan_accepted(before));
                assert(spec_plan_accepted(shorter));
                lemma_accepted_plan_lists_each_predecessor_earlier(shorter);
            }
        }
    }
}

/// The rule of the spec meets the statement `refused_plan_repeats_name_or_lists_predecessor_not_earlier`.
proof fn lemma_refused_plan_repeats_name_or_lists_predecessor_not_earlier(
    plan: Seq<PlannedOperation>,
)
    ensures
        refused_plan_repeats_name_or_lists_predecessor_not_earlier(plan, spec_plan_accepted(plan)),
    decreases plan.len(), if plan.len() > 0 { plan.last().predecessors.len() } else { 0 },
{
    reveal_with_fuel(each_name_is_in, 3);
    if !spec_plan_accepted(plan) {
        let last = plan.last();
        let before = plan.drop_last();
        if last.predecessors.len() == 0 {
            if !spec_plan_accepted(before) {
                lemma_refused_plan_repeats_name_or_lists_predecessor_not_earlier(before);
            } else {
                assert(has_operation(last.name, before));
                if before.last().name != last.name {
                    let shorter = before.drop_last().push(last);
                    assert(shorter.drop_last() =~= before.drop_last());
                    assert(!spec_plan_accepted(shorter));
                    lemma_refused_plan_repeats_name_or_lists_predecessor_not_earlier(shorter);
                }
            }
        } else if before.len() > 0 {
            let missing = last.predecessors.last();
            let fewer = PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() };
            assert(before.push(fewer).drop_last() =~= before);
            if !spec_plan_accepted(before.push(fewer)) {
                lemma_refused_plan_repeats_name_or_lists_predecessor_not_earlier(before.push(fewer));
            } else {
                assert(!has_operation(missing, before));
                let one = PlannedOperation { name: last.name, predecessors: seq![missing] };
                let shorter = before.drop_last().push(one);
                assert(shorter.drop_last() =~= before.drop_last());
                assert(!each_name_is_in(one.predecessors, before.drop_last()));
                assert(!spec_plan_accepted(shorter));
                lemma_refused_plan_repeats_name_or_lists_predecessor_not_earlier(shorter);
            }
        }
    }
}

/// The rule of the spec meets the statement `predecessors_are_done_only_if_each_is_done_and_merged`.
proof fn lemma_predecessors_are_done_only_if_each_is_done_and_merged(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
)
    ensures
        predecessors_are_done_only_if_each_is_done_and_merged(
            predecessors,
            statuses,
            spec_predecessors_done(predecessors, statuses),
        ),
    decreases predecessors.len(), statuses.len(),
{
    reveal_with_fuel(spec_predecessors_done, 3);
    reveal_with_fuel(each_status_is_finished, 3);
    if predecessors.len() > 0 && spec_predecessors_done(predecessors, statuses) {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        lemma_predecessors_are_done_only_if_each_is_done_and_merged(predecessors.drop_last(), statuses);
        assert(seq![name].drop_last() =~= seq![]);
        if status.name != name {
            assert(spec_predecessors_done(seq![name], before));
            lemma_predecessors_are_done_only_if_each_is_done_and_merged(seq![name], before);
        } else if before.len() > 0 {
            let shorter = before.drop_last().push(status);
            assert(shorter.drop_last() =~= before.drop_last());
            assert(spec_predecessors_done(seq![name], shorter));
            lemma_predecessors_are_done_only_if_each_is_done_and_merged(seq![name], shorter);
        }
    }
}

/// The rule of the spec meets the statement `predecessors_are_not_done_only_if_one_is_unfinished_or_unknown`.
proof fn lemma_predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
    predecessors: Seq<Name>,
    statuses: Seq<OperationStatus>,
)
    ensures
        predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
            predecessors,
            statuses,
            spec_predecessors_done(predecessors, statuses),
        ),
    decreases predecessors.len(), statuses.len(),
{
    reveal_with_fuel(spec_predecessors_done, 3);
    reveal_with_fuel(each_status_is_finished, 3);
    if !spec_predecessors_done(predecessors, statuses) {
        let name = predecessors.last();
        let status = statuses.last();
        let before = statuses.drop_last();
        assert(seq![name].drop_last() =~= seq![]);
        if !spec_predecessors_done(predecessors.drop_last(), statuses) {
            lemma_predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(
                predecessors.drop_last(),
                statuses,
            );
        } else if statuses.len() > 0 {
            if status.name != name {
                assert(!spec_predecessors_done(seq![name], before));
                lemma_predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(seq![name], before);
            } else if before.len() > 0 {
                let shorter = before.drop_last().push(status);
                assert(shorter.drop_last() =~= before.drop_last());
                if is_finished(status) && (before.last().name != name || is_finished(before.last())) {
                    assert(!spec_predecessors_done(seq![name], shorter));
                    lemma_predecessors_are_not_done_only_if_one_is_unfinished_or_unknown(seq![name], shorter);
                }
            }
        }
    }
}

/// The rule of the spec meets the statement `outputs_overlap_only_if_one_entry_starts_another`.
proof fn lemma_outputs_overlap_only_if_one_entry_starts_another(
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
)
    ensures
        outputs_overlap_only_if_one_entry_starts_another(first, second, spec_outputs_overlap(first, second)),
    decreases first.len(), second.len(),
{
    reveal_with_fuel(spec_outputs_overlap, 3);
    if spec_outputs_overlap(first, second) {
        let a = parts_of(first.last());
        let b = parts_of(second.last());
        assert(a.subrange(0, a.len() as int) =~= a);
        assert(b.subrange(0, b.len() as int) =~= b);
        assert(seq![first.last()].drop_last() =~= seq![]);
        if second.len() == 0 {
            lemma_outputs_overlap_only_if_one_entry_starts_another(first.drop_last(), second);
        } else if spec_outputs_overlap(first.drop_last(), second) {
            lemma_outputs_overlap_only_if_one_entry_starts_another(first.drop_last(), second);
        } else if !entries_overlap(first.last(), second.last()) {
            assert(spec_outputs_overlap(seq![first.last()], second.drop_last()));
            lemma_outputs_overlap_only_if_one_entry_starts_another(seq![first.last()], second.drop_last());
        }
    }
}

/// The rule of the spec meets the statement `outputs_overlap_when_one_entry_starts_another`.
proof fn lemma_outputs_overlap_when_one_entry_starts_another(
    first: Seq<AllowedOutput>,
    second: Seq<AllowedOutput>,
)
    ensures
        outputs_overlap_when_one_entry_starts_another(first, second, spec_outputs_overlap(first, second)),
    decreases first.len(), second.len(),
{
    reveal_with_fuel(spec_outputs_overlap, 3);
    if first.len() > 0 && second.len() > 0 && !spec_outputs_overlap(first, second) {
        let a = parts_of(first.last());
        let b = parts_of(second.last());
        assert(a.subrange(0, a.len() as int) =~= a);
        assert(b.subrange(0, b.len() as int) =~= b);
        assert(!entries_overlap(first.last(), second.last()));
        assert(seq![first.last()].drop_last() =~= seq![]);
        assert(!spec_outputs_overlap(seq![first.last()], second.drop_last()));
        lemma_outputs_overlap_when_one_entry_starts_another(seq![first.last()], second.drop_last());
        lemma_outputs_overlap_when_one_entry_starts_another(first.drop_last(), second);
    }
}

/// The rule of the spec meets the statement `nothing_starts_that_conflicts_with_another_holder`.
proof fn lemma_nothing_starts_that_conflicts_with_another_holder(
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
        lemma_nothing_starts_that_conflicts_with_another_holder(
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
            lemma_nothing_overlaps_with_no_entries(operation.outputs);
            lemma_nothing_overlaps_with_no_entries(operation.inputs);
            assert(spec_free_capacity(writes, running_sessions, session_limit, seq![holder_writes]));
            lemma_nothing_starts_that_conflicts_with_another_holder(
                writes,
                running_sessions,
                session_limit,
                seq![holder_writes],
            );
            assert(spec_free_capacity(reads, running_sessions, session_limit, seq![holder_writes]));
            lemma_nothing_starts_that_conflicts_with_another_holder(
                reads,
                running_sessions,
                session_limit,
                seq![holder_writes],
            );
            assert(spec_free_capacity(writes, running_sessions, session_limit, seq![holder_reads]));
            lemma_nothing_starts_that_conflicts_with_another_holder(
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
            lemma_nothing_overlaps_with_no_entries(operation.outputs);
            lemma_nothing_overlaps_with_no_entries(fewer.outputs);
            lemma_nothing_overlaps_with_no_entries(one.outputs);
            assert(!entries_overlap(entry, holder.outputs.last()));
            assert(!spec_outputs_overlap(one.outputs, shorter.outputs));
            lemma_nothing_starts_that_conflicts_with_another_holder(
                one,
                running_sessions,
                session_limit,
                seq![shorter],
            );
            lemma_nothing_starts_that_conflicts_with_another_holder(
                fewer,
                running_sessions,
                session_limit,
                seq![holder],
            );
        }
    }
}

/// The rule of the spec meets the statement `operation_waits_only_for_the_session_limit_or_a_conflicting_holder`.
proof fn lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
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
            lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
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
            lemma_nothing_overlaps_with_no_entries(operation.outputs);
            lemma_nothing_overlaps_with_no_entries(operation.inputs);
            if spec_outputs_overlap(operation.outputs, holder.outputs) {
                lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                    writes,
                    running_sessions,
                    session_limit,
                    seq![holder_writes],
                );
            } else if spec_outputs_overlap(operation.inputs, holder.outputs) {
                lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                    reads,
                    running_sessions,
                    session_limit,
                    seq![holder_writes],
                );
            } else {
                assert(spec_outputs_overlap(operation.outputs, holder.inputs));
                lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                    writes,
                    running_sessions,
                    session_limit,
                    seq![holder_reads],
                );
            }
        } else {
            lemma_nothing_overlaps_with_no_entries(operation.outputs);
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
            lemma_nothing_overlaps_with_no_entries(operation.outputs);
            lemma_nothing_overlaps_with_no_entries(fewer.outputs);
            lemma_nothing_overlaps_with_no_entries(one.outputs);
            if spec_outputs_overlap(fewer.outputs, holder.outputs) {
                lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
                    fewer,
                    running_sessions,
                    session_limit,
                    seq![holder],
                );
            } else if !entries_overlap(entry, holder.outputs.last()) {
                assert(spec_outputs_overlap(one.outputs, shorter.outputs));
                lemma_operation_waits_only_for_the_session_limit_or_a_conflicting_holder(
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
proof fn lemma_nothing_overlaps_with_no_entries(list: Seq<AllowedOutput>)
    ensures
        !spec_outputs_overlap(list, seq![]),
    decreases list.len(),
{
    if list.len() > 0 {
        lemma_nothing_overlaps_with_no_entries(list.drop_last());
    }
}

} // verus!
