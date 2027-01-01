// The code that decides whether a repair of the plan counts.
//
// The driver reads both plans and hands in plain values. Each function takes any value, so none has a `requires`.
//
// Each rule of the spec takes the last item off a sequence. Each loop here goes from the first item to the last, and
// its invariant says that the result so far is the rule at the first `i` items.
use vstd::prelude::*;
use crate::facts::decide::*;
use crate::facts::spec::*;
use crate::plan_repair::spec::*;
use crate::ready::decide::*;
use crate::ready::spec::*;
use crate::statements::*;

verus! {

/// One task of the plan. See `Task`.
pub struct ExecTask {
    pub name: Vec<u8>,
    pub kind: Vec<u8>,
    pub waits: Vec<Vec<u8>>,
    pub inputs: Vec<ExecAllowedOutput>,
    pub outputs: Vec<ExecAllowedOutput>,
    pub text: Vec<u8>,
}

impl View for ExecTask {
    type V = Task;

    open spec fn view(&self) -> Task {
        Task {
            name: self.name@,
            kind: self.kind@,
            waits: view_each(self.waits@),
            inputs: view_each(self.inputs@),
            outputs: view_each(self.outputs@),
            text: self.text@,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Equal values
// ---------------------------------------------------------------------------------------------------------------------

/// The two texts have the same bytes.
fn same_bytes(left: &Vec<u8>, right: &Vec<u8>) -> (r: bool)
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

/// The first names of `list` are the names of `start`.
fn names_start_with(list: &Vec<Vec<u8>>, start: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == (view_each(list@).len() >= view_each(start@).len()
            && view_each(list@).subrange(0, view_each(start@).len() as int) == view_each(start@)),
{
    if list.len() < start.len() {
        return false;
    }
    let ghost first = view_each(list@).subrange(0, start.len() as int);
    let mut i: usize = 0;
    while i < start.len()
        invariant
            i <= start.len() <= list.len(),
            first == view_each(list@).subrange(0, start.len() as int),
            forall|k: int| 0 <= k < i ==> #[trigger] first[k] == view_each(start@)[k],
        decreases start.len() - i,
    {
        if !same_bytes(&list[i], &start[i]) {
            assert(first[i as int] != view_each(start@)[i as int]);
            return false;
        }
        i += 1;
    }
    assert(first =~= view_each(start@));
    true
}

/// The two lists have the same names in the same order.
fn same_names(left: &Vec<Vec<u8>>, right: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == (view_each(left@) == view_each(right@)),
{
    if left.len() != right.len() {
        assert(view_each(left@).len() != view_each(right@).len());
        return false;
    }
    assert(view_each(left@).subrange(0, left.len() as int) =~= view_each(left@));
    names_start_with(left, right)
}

/// The two entries have the same kind and the same parts.
fn same_entry(left: &ExecAllowedOutput, right: &ExecAllowedOutput) -> (r: bool)
    ensures
        r == (left@ == right@),
{
    match (left, right) {
        (ExecAllowedOutput::File(a), ExecAllowedOutput::File(b)) => same_names(a, b),
        (ExecAllowedOutput::Directory(a), ExecAllowedOutput::Directory(b)) => same_names(a, b),
        _ => false,
    }
}

/// The two lists have the same entries in the same order.
fn same_entries(left: &Vec<ExecAllowedOutput>, right: &Vec<ExecAllowedOutput>) -> (r: bool)
    ensures
        r == (view_each(left@) == view_each(right@)),
{
    if left.len() != right.len() {
        assert(view_each(left@).len() != view_each(right@).len());
        return false;
    }
    let mut i: usize = 0;
    while i < left.len()
        invariant
            i <= left.len() == right.len(),
            forall|k: int| 0 <= k < i ==> #[trigger] view_each(left@)[k] == view_each(right@)[k],
        decreases left.len() - i,
    {
        if !same_entry(&left[i], &right[i]) {
            assert(view_each(left@)[i as int] != view_each(right@)[i as int]);
            return false;
        }
        i += 1;
    }
    assert(view_each(left@) =~= view_each(right@));
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 1: each old task is still there
// ---------------------------------------------------------------------------------------------------------------------

/// The second task is the first one after a repair of `stuck`.
fn same_task(old: &ExecTask, new: &ExecTask, stuck: &Vec<u8>) -> (r: bool)
    ensures
        r == is_same_task(old@, new@, stuck@),
{
    if !same_bytes(&new.name, &old.name) || !same_bytes(&new.kind, &old.kind) || !same_bytes(&new.text, &old.text) {
        return false;
    }
    if !same_entries(&new.inputs, &old.inputs) || !same_entries(&new.outputs, &old.outputs) {
        return false;
    }
    if same_bytes(&old.name, stuck) {
        names_start_with(&new.waits, &old.waits)
    } else {
        same_names(&new.waits, &old.waits)
    }
}

/// Some task of the list is this one, after a repair of `stuck`.
fn task_is_kept(old: &ExecTask, tasks: &Vec<ExecTask>, stuck: &Vec<u8>) -> (r: bool)
    ensures
        r == is_kept_in(old@, view_each(tasks@), stuck@),
{
    let ghost all = view_each(tasks@);
    let mut found = false;
    let mut i: usize = 0;
    while i < tasks.len()
        invariant
            all == view_each(tasks@),
            i <= tasks.len(),
            found == is_kept_in(old@, all.take(i as int), stuck@),
        decreases tasks.len() - i,
    {
        proof {
            lemma_one_more(all, i as int);
        }
        found = found || same_task(old, &tasks[i], stuck);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    found
}

/// Each task of `before` is in `after`, with the same files, the same kind and all its waits.
pub fn tasks_kept(before: &Vec<ExecTask>, after: &Vec<ExecTask>, stuck: &Vec<u8>) -> (r: bool)
    ensures
        old_tasks_are_kept_only_with_their_files_and_all_their_waits(view_each(before@), view_each(after@), stuck@, r),
        old_tasks_are_not_kept_only_if_one_is_missing_or_changed(view_each(before@), view_each(after@), stuck@, r),
        r == spec_tasks_kept(view_each(before@), view_each(after@), stuck@),
{
    let ghost all = view_each(before@);
    let mut kept = true;
    let mut i: usize = 0;
    while i < before.len()
        invariant
            all == view_each(before@),
            i <= before.len(),
            kept == spec_tasks_kept(all.take(i as int), view_each(after@), stuck@),
        decreases before.len() - i,
    {
        proof {
            lemma_one_more(all, i as int);
        }
        kept = kept && task_is_kept(&before[i], after, stuck);
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_old_tasks_are_kept_only_with_their_files_and_all_their_waits(all, view_each(after@), stuck@);
        lemma_old_tasks_are_not_kept_only_if_one_is_missing_or_changed(all, view_each(after@), stuck@);
    }
    kept
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 2: each name is in a list
// ---------------------------------------------------------------------------------------------------------------------

/// The list has this name.
fn name_is_listed(name: &Vec<u8>, list: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == is_listed(name@, view_each(list@)),
{
    let ghost all = view_each(list@);
    let mut found = false;
    let mut i: usize = 0;
    while i < list.len()
        invariant
            all == view_each(list@),
            i <= list.len(),
            found == is_listed(name@, all.take(i as int)),
        decreases list.len() - i,
    {
        proof {
            lemma_one_more(all, i as int);
        }
        found = found || same_bytes(&list[i], name);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    found
}

/// The list has each of these names.
pub fn all_listed(names: &Vec<Vec<u8>>, list: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        names_count_as_listed_only_if_the_list_has_each_one(view_each(names@), view_each(list@), r),
        names_count_as_not_listed_only_if_the_list_lacks_one(view_each(names@), view_each(list@), r),
        r == spec_all_listed(view_each(names@), view_each(list@)),
{
    let ghost all = view_each(names@);
    let mut listed = true;
    let mut i: usize = 0;
    while i < names.len()
        invariant
            all == view_each(names@),
            i <= names.len(),
            listed == spec_all_listed(all.take(i as int), view_each(list@)),
        decreases names.len() - i,
    {
        proof {
            lemma_one_more(all, i as int);
        }
        listed = listed && name_is_listed(&names[i], list);
        i += 1;
    }
    proof {
        assert(all.take(i as int) =~= all);
        lemma_names_count_as_listed_only_if_the_list_has_each_one(all, view_each(list@));
        lemma_names_count_as_not_listed_only_if_the_list_lacks_one(all, view_each(list@));
    }
    listed
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 3: the repair is accepted
// ---------------------------------------------------------------------------------------------------------------------

/// The repair counts, given what the other checks found.
pub fn repair_accepted(f: &RepairFacts) -> (r: bool)
    ensures
        accepted_repair_removes_nothing_and_makes_no_circle(*f, r),
        accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files(*f, r),
        accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit(*f, r),
        refused_repair_breaks_one_of_the_rules(*f, r),
        r == spec_repair_accepted(*f),
{
    let keeps_the_plan = f.stuck_is_known && f.has_an_order && f.keeps_old_tasks;
    let adds_good_tasks = f.new_kinds_exist && f.new_tasks_leave_protected_files && f.new_tasks_are_needed;
    let needs_no_owner = f.new_tasks <= f.most_new_tasks && f.earlier_repairs == 0;
    keeps_the_plan && adds_good_tasks && needs_no_owner
}

// ---------------------------------------------------------------------------------------------------------------------
// The whole check
// ---------------------------------------------------------------------------------------------------------------------

/// A copy of the text.
fn copy_bytes(bytes: &Vec<u8>) -> (r: Vec<u8>)
    ensures
        r@ == bytes@,
{
    let mut out: Vec<u8> = Vec::new();
    let mut i: usize = 0;
    while i < bytes.len()
        invariant
            i <= bytes.len(),
            out@ == bytes@.take(i as int),
        decreases bytes.len() - i,
    {
        out.push(bytes[i]);
        assert(out@ =~= bytes@.take(i + 1));
        i += 1;
    }
    assert(out@ =~= bytes@);
    out
}

/// Add a copy of each name to the end of the list.
fn add_names(list: &mut Vec<Vec<u8>>, names: &Vec<Vec<u8>>)
    ensures
        view_each(final(list)@) == view_each(old(list)@) + view_each(names@),
{
    let ghost start = view_each(list@);
    let ghost all = view_each(names@);
    let mut i: usize = 0;
    assert(start + all.take(0) =~= start);
    while i < names.len()
        invariant
            all == view_each(names@),
            i <= names.len(),
            view_each(list@) == start + all.take(i as int),
        decreases names.len() - i,
    {
        let ghost was = list@;
        list.push(copy_bytes(&names[i]));
        proof {
            lemma_view_of_one_more(was, list@.last());
        }
        assert(view_each(list@) =~= start + all.take(i + 1));
        i += 1;
    }
    assert(all.take(i as int) =~= all);
}

/// The name of each task.
fn names_in(tasks: &Vec<ExecTask>) -> (r: Vec<Vec<u8>>)
    ensures
        view_each(r@) == names_of(view_each(tasks@)),
{
    let ghost all = names_of(view_each(tasks@));
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut i: usize = 0;
    assert(view_each(out@) =~= all.take(0));
    while i < tasks.len()
        invariant
            all == names_of(view_each(tasks@)),
            i <= tasks.len(),
            view_each(out@) == all.take(i as int),
        decreases tasks.len() - i,
    {
        let ghost was = out@;
        out.push(copy_bytes(&tasks[i].name));
        proof {
            lemma_view_of_one_more(was, out@.last());
        }
        assert(view_each(out@) =~= all.take(i + 1));
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    out
}

/// The name and the waits of each task.
fn planned(tasks: &Vec<ExecTask>) -> (r: Vec<ExecPlannedOperation>)
    ensures
        view_each(r@) == waits_of(view_each(tasks@)),
{
    let ghost all = waits_of(view_each(tasks@));
    let mut out: Vec<ExecPlannedOperation> = Vec::new();
    let mut i: usize = 0;
    assert(view_each(out@) =~= all.take(0));
    while i < tasks.len()
        invariant
            all == waits_of(view_each(tasks@)),
            i <= tasks.len(),
            view_each(out@) == all.take(i as int),
        decreases tasks.len() - i,
    {
        let mut predecessors: Vec<Vec<u8>> = Vec::new();
        add_names(&mut predecessors, &tasks[i].waits);
        assert(view_each(predecessors@) =~= view_each(tasks@[i as int].waits@));
        let ghost was = out@;
        out.push(ExecPlannedOperation { name: copy_bytes(&tasks[i].name), predecessors });
        proof {
            lemma_view_of_one_more(was, out@.last());
        }
        assert(view_each(out@) =~= all.take(i + 1));
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    out
}

/// This path has at least one part, and each part can be the name of a file or a directory.
fn path_is_real(path: &Vec<Vec<u8>>) -> (r: bool)
    ensures
        r == is_real_path(view_each(path@)),
{
    let ghost all = view_each(path@);
    let mut valid = true;
    let mut i: usize = 0;
    while i < path.len()
        invariant
            all == view_each(path@),
            i <= path.len(),
            valid == each_part_is_name(all.take(i as int)),
        decreases path.len() - i,
    {
        proof {
            lemma_one_more(all, i as int);
        }
        valid = valid && part_is_name(&path[i]);
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    valid && path.len() != 0
}

/// Each of these entries is a real path.
fn paths_are_real(entries: &Vec<ExecAllowedOutput>) -> (r: bool)
    ensures
        r == each_path_is_real(view_each(entries@)),
{
    let ghost all = view_each(entries@);
    let mut valid = true;
    let mut i: usize = 0;
    while i < entries.len()
        invariant
            all == view_each(entries@),
            i <= entries.len(),
            valid == each_path_is_real(all.take(i as int)),
        decreases entries.len() - i,
    {
        proof {
            lemma_one_more(all, i as int);
        }
        let this = match &entries[i] {
            ExecAllowedOutput::File(path) => path_is_real(path),
            ExecAllowedOutput::Directory(path) => path_is_real(path),
        };
        valid = valid && this;
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    valid
}

/// What the plan after the repair holds that is new.
struct Added {
    names: Vec<Vec<u8>>,
    kinds: Vec<Vec<u8>>,
    /// Every wait of the stuck task and of the new tasks.
    waits: Vec<Vec<u8>>,
    leave_protected_files: bool,
}

fn added(before: &Vec<ExecTask>, after: &Vec<ExecTask>, stuck: &Vec<u8>, protected: &Vec<ExecAllowedOutput>) -> (r: Added)
    ensures
        ({
            let new = new_tasks(view_each(before@), view_each(after@));
            &&& view_each(r.names@) == names_of(new)
            &&& view_each(r.kinds@) == kinds_of(new)
            &&& view_each(r.waits@) == waits_that_need_a_new_task(view_each(before@), view_each(after@), stuck@)
            &&& r.leave_protected_files == tasks_leave(new, view_each(protected@))
        }),
{
    let ghost old = view_each(before@);
    let ghost all = view_each(after@);
    let known = names_in(before);
    let mut r = Added { names: Vec::new(), kinds: Vec::new(), waits: Vec::new(), leave_protected_files: true };
    let mut i: usize = 0;
    proof {
        assert(view_each(r.names@) =~= names_of(new_tasks(old, all.take(0))));
        assert(view_each(r.kinds@) =~= kinds_of(new_tasks(old, all.take(0))));
        assert(view_each(r.waits@) =~= waits_that_need_a_new_task(old, all.take(0), stuck@));
    }
    while i < after.len()
        invariant
            old == view_each(before@),
            all == view_each(after@),
            view_each(known@) == names_of(old),
            i <= after.len(),
            view_each(r.names@) == names_of(new_tasks(old, all.take(i as int))),
            view_each(r.kinds@) == kinds_of(new_tasks(old, all.take(i as int))),
            view_each(r.waits@) == waits_that_need_a_new_task(old, all.take(i as int), stuck@),
            r.leave_protected_files == tasks_leave(new_tasks(old, all.take(i as int)), view_each(protected@)),
        decreases after.len() - i,
    {
        let task = &after[i];
        let is_new = !name_is_listed(&task.name, &known);
        let ghost earlier = new_tasks(old, all.take(i as int));
        proof {
            lemma_one_more(all, i as int);
        }
        if is_new {
            let ghost names = r.names@;
            let ghost kinds = r.kinds@;
            r.names.push(copy_bytes(&task.name));
            r.kinds.push(copy_bytes(&task.kind));
            r.leave_protected_files = r.leave_protected_files && paths_are_real(&task.outputs)
                && !outputs_overlap(&task.outputs, protected);
            proof {
                lemma_view_of_one_more(names, r.names@.last());
                lemma_view_of_one_more(kinds, r.kinds@.last());
                assert(earlier.push(task@).drop_last() =~= earlier);
                assert(view_each(r.names@) =~= names_of(earlier.push(task@)));
                assert(view_each(r.kinds@) =~= kinds_of(earlier.push(task@)));
            }
        }
        if is_new || same_bytes(&task.name, stuck) {
            add_names(&mut r.waits, &task.waits);
        }
        i += 1;
    }
    assert(all.take(i as int) =~= all);
    r
}

/// The repair turns the plan `before` into the plan `after`, and it counts. The driver uses the new plan only then.
pub fn repair_counts(
    before: &Vec<ExecTask>,
    after: &Vec<ExecTask>,
    stuck: &Vec<u8>,
    kinds: &Vec<Vec<u8>>,
    protected: &Vec<ExecAllowedOutput>,
    most_new_tasks: u64,
    earlier_repairs: u32,
) -> (r: bool)
    ensures
        r == repair_is_accepted(
            view_each(before@),
            view_each(after@),
            stuck@,
            view_each(kinds@),
            view_each(protected@),
            most_new_tasks,
            earlier_repairs,
        ),
{
    let new = added(before, after, stuck, protected);
    let order = planned(after);
    let known = names_in(before);
    let has_an_order = plan_accepted(&order);
    proof {
        crate::ready::complete::plan_accepted_statements_determine_spec(view_each(order@), has_an_order);
        assert(view_each(new.names@).len() == new.names@.len());
    }
    repair_accepted(&RepairFacts {
        stuck_is_known: name_is_listed(stuck, &known),
        has_an_order,
        keeps_old_tasks: tasks_kept(before, after, stuck),
        new_kinds_exist: all_listed(&new.kinds, kinds),
        new_tasks_leave_protected_files: protected.len() != 0 && paths_are_real(protected) && new.leave_protected_files,
        new_tasks_are_needed: all_listed(&new.names, &new.waits),
        new_tasks: new.names.len() as u64,
        most_new_tasks,
        earlier_repairs,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Proofs
// ---------------------------------------------------------------------------------------------------------------------

/// The views of a list with one more item are the views of the list, and the view of that item.
proof fn lemma_view_of_one_more<T: View>(items: Seq<T>, item: T)
    ensures
        view_each(items.push(item)) == view_each(items).push(item@),
{
    assert(view_each(items.push(item)) =~= view_each(items).push(item@));
}

/// The first `i + 1` items are the first `i` items and the item at `i`.
proof fn lemma_one_more<T>(items: Seq<T>, i: int)
    requires
        0 <= i < items.len(),
    ensures
        items.take(i + 1).last() == items[i],
        items.take(i + 1).drop_last() =~= items.take(i),
{
}

/// The rule of the spec meets the statement `names_count_as_listed_only_if_the_list_has_each_one`.
proof fn lemma_names_count_as_listed_only_if_the_list_has_each_one(names: Seq<Name>, list: Seq<Name>)
    ensures
        names_count_as_listed_only_if_the_list_has_each_one(names, list, spec_all_listed(names, list)),
    decreases names.len(), list.len(),
{
    reveal_with_fuel(spec_all_listed, 2);
    if names.len() > 0 && spec_all_listed(names, list) {
        lemma_names_count_as_listed_only_if_the_list_has_each_one(names.drop_last(), list);
        if list.last() != names.last() {
            assert(seq![names.last()].drop_last() =~= seq![]);
            lemma_names_count_as_listed_only_if_the_list_has_each_one(seq![names.last()], list.drop_last());
        }
    }
}

/// The rule of the spec meets the statement `names_count_as_not_listed_only_if_the_list_lacks_one`.
proof fn lemma_names_count_as_not_listed_only_if_the_list_lacks_one(names: Seq<Name>, list: Seq<Name>)
    ensures
        names_count_as_not_listed_only_if_the_list_lacks_one(names, list, spec_all_listed(names, list)),
    decreases names.len(), list.len(),
{
    reveal_with_fuel(spec_all_listed, 2);
    if !spec_all_listed(names, list) {
        if !spec_all_listed(names.drop_last(), list) {
            lemma_names_count_as_not_listed_only_if_the_list_lacks_one(names.drop_last(), list);
        } else if list.len() > 0 {
            assert(seq![names.last()].drop_last() =~= seq![]);
            lemma_names_count_as_not_listed_only_if_the_list_lacks_one(seq![names.last()], list.drop_last());
        }
    }
}

/// The rule of the spec meets the statement `old_tasks_are_kept_only_with_their_files_and_all_their_waits`.
proof fn lemma_old_tasks_are_kept_only_with_their_files_and_all_their_waits(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    ensures
        old_tasks_are_kept_only_with_their_files_and_all_their_waits(before, after, stuck, spec_tasks_kept(before, after, stuck)),
    decreases before.len(), after.len(),
{
    reveal_with_fuel(spec_tasks_kept, 2);
    if before.len() > 0 && spec_tasks_kept(before, after, stuck) {
        let old = before.last();
        lemma_old_tasks_are_kept_only_with_their_files_and_all_their_waits(before.drop_last(), after, stuck);
        if !is_same_task(old, after.last(), stuck) {
            assert(seq![old].drop_last() =~= seq![]);
            lemma_old_tasks_are_kept_only_with_their_files_and_all_their_waits(seq![old], after.drop_last(), stuck);
        }
    }
}

/// The rule of the spec meets the statement `old_tasks_are_not_kept_only_if_one_is_missing_or_changed`.
proof fn lemma_old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before: Seq<Task>, after: Seq<Task>, stuck: Name)
    ensures
        old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before, after, stuck, spec_tasks_kept(before, after, stuck)),
    decreases before.len(), after.len(),
{
    reveal_with_fuel(spec_tasks_kept, 2);
    if !spec_tasks_kept(before, after, stuck) {
        let old = before.last();
        if !spec_tasks_kept(before.drop_last(), after, stuck) {
            lemma_old_tasks_are_not_kept_only_if_one_is_missing_or_changed(before.drop_last(), after, stuck);
        } else if after.len() > 0 {
            assert(seq![old].drop_last() =~= seq![]);
            lemma_old_tasks_are_not_kept_only_if_one_is_missing_or_changed(seq![old], after.drop_last(), stuck);
        }
    }
}

} // verus!
