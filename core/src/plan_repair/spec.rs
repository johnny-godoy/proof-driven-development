// Whether a repair of the plan counts: it may add, and never remove.
//
// Sources: proposal 0023 sections 2 and 3, decision 0015, and `docs/method/parallel-work.md`, "Repairing the plan" and
// "Checking the orchestrator". Where they differ, the decision ranks first and the proposal second.
//
// The check compares two whole plans, the one before the repair and the one after it. So it does not trust the program
// that made the second one from the first one.
//
// Three rules are under mutation, and each has a name that starts with `spec_`. `repair_is_accepted` puts them together
// with the check of the order (`ready`) and the check of the files (`ready`), which are proved already. Each rule over a
// sequence takes the last item off, so `by (compute)` can evaluate it at a concrete input.
//
// Duties of the driver. The check is right only when the driver keeps these.
//
// - G1. `before` is the plan that counts now: every task file of one commit, each accepted repair that this commit does not
//   hold yet, and each task that the driver made from a postponed problem. Each task is in it once, and it passed the
//   check of the order. `after` is the plan that the driver will use, and nothing else goes into it. Check again when
//   `before`, `after`, `kinds` or `protected` changes. An approval can make a file protected after the repair, so also
//   check the files of a new task again before each of its sessions.
// - G2. `text` holds everything of a task that the other fields do not hold: the words of the task, its role and the rest
//   of its file. It does not hold the place of the task in the list.
// - G3. The plan holds each unit too, as a task with a name that no task can have, and with everything that the unit waits
//   for. So a task can wait for a unit, and a circle through a unit is seen.
// - G4. New waits of the stuck task go at the end of its list, because the check compares the lists from the start.
// - G5. `after` is sorted: each task comes after the ones that it waits for. An unsorted plan is refused.
// - G6. `kinds` lists the kinds that have at least one gate and that a person can use for a task. The steps of a unit are
//   not in it.
// - G7. `protected` lists every protected path of `pdd.toml` and of pdd itself, every statement, spec and mutant of an
//   approved unit, the held-out files, the accepted decisions, the task files and the log of the driver. Make each entry by
//   the rules in `facts/spec.rs`: remove one final `/`, then split at each `/`. The check refuses a part that is empty,
//   `.` or `..`. It does not see that `.PDD` and `.pdd` can be one directory, or that a link leads into a
//   protected one: the check of the changed files after the session sees that.
// - G8. `stuck` is the task whose block the repair answers. It is never a unit or a step of a unit.
// - G9. `earlier_repairs` counts the repairs of this task since the last answer that the owner gave to a block of it. An
//   answer that the driver writes itself is not one. Each of the four repairs counts, also an answer from a decision. The
//   repair that is checked now does not count, also when it is checked again. A task that a repair made starts with
//   one, so when it gets stuck, the owner is asked. The count is in the log before the repair is used. The block count
//   of the state machine cannot serve here: it is zero again after a repair.
// - G10. The name of a new task is one that no task had before, also not one that left the plan.
// - G11. Refuse a wait for a Cancelled task, and a repair with no effect: no new task, and no new wait for an unfinished
//   task that the stuck one does not wait for already, directly or through others. An answer from a decision changes no plan. It goes through the
//   check with `after` equal to `before`, and this duty does not hold for it.
// - G12. A repair that is refused goes to the owner as the block that it answers. It is no new block.
// - G13. `most_new_tasks` is the limit in `pdd.toml`, or four when it gives none.
// - G14. The files that the stuck task holds do not stop a task that it waits for since its repair, directly or through
//   others. Otherwise each waits for the other for ever, because a split keeps the files of the task that it splits.
// - G15. The repair is one of the four, in the form of `schemas/repair.toml`. The pull request says at the
//   top each file of a new task that no task of the owner names.
use vstd::prelude::*;
use crate::facts::spec::*;
use crate::ready::spec::*;

verus! {

/// One task of the plan.
pub struct Task {
    pub name: Name,
    /// The kind of the task, which decides its gates.
    pub kind: Name,
    /// The tasks that must finish before it: `after` in its file.
    pub waits: Seq<Name>,
    pub inputs: Seq<AllowedOutput>,
    pub outputs: Seq<AllowedOutput>,
    /// The rest of its file.
    pub text: Seq<u8>,
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 1: each old task is still there
// ---------------------------------------------------------------------------------------------------------------------

/// The second task is the first one after a repair of the task with the name `stuck`.
///
/// Proposal 0023, section 3: "each old task is still there, with the same files, the same kind and all its waits".
/// Section 2: a repair adds a task "that the blocked one waits for", or makes "the blocked task wait for a task or a unit
/// that exists". So only the stuck task gets new waits. They come after its old ones (G4).
pub open spec fn is_same_task(old: Task, new: Task, stuck: Name) -> bool {
    &&& new.name == old.name
    &&& new.kind == old.kind
    &&& new.inputs == old.inputs
    &&& new.outputs == old.outputs
    &&& new.text == old.text
    &&& if old.name == stuck {
        new.waits.len() >= old.waits.len() && new.waits.subrange(0, old.waits.len() as int) == old.waits
    } else {
        new.waits == old.waits
    }
}

/// Some task of the list is this one, after a repair of `stuck`.
pub open spec fn is_kept_in(old: Task, tasks: Seq<Task>, stuck: Name) -> bool
    decreases tasks.len(),
{
    tasks.len() > 0 && (is_same_task(old, tasks.last(), stuck) || is_kept_in(old, tasks.drop_last(), stuck))
}

/// Each task of `before` is in `after`. The order of the two plans does not matter.
pub open spec fn spec_tasks_kept(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> bool
    decreases before.len(),
{
    before.len() == 0 || {
        &&& is_kept_in(before.last(), after, stuck)
        &&& spec_tasks_kept(before.drop_last(), after, stuck)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 2: each name is in a list
// ---------------------------------------------------------------------------------------------------------------------

/// The list has this name.
pub open spec fn is_listed(name: Name, list: Seq<Name>) -> bool
    decreases list.len(),
{
    list.len() > 0 && (list.last() == name || is_listed(name, list.drop_last()))
}

/// The list has each of these names. It is asked twice: "each new task has a kind that exists" (proposal 0023, section
/// 3), and each new task is one that another task waits for (section 2: "Adds smaller tasks before the blocked one", and
/// "one task that the blocked one waits for").
pub open spec fn spec_all_listed(names: Seq<Name>, list: Seq<Name>) -> bool
    decreases names.len(),
{
    names.len() == 0 || {
        &&& is_listed(names.last(), list)
        &&& spec_all_listed(names.drop_last(), list)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Rule 3: the repair is accepted
// ---------------------------------------------------------------------------------------------------------------------

/// What the other checks found about one repair.
pub struct RepairFacts {
    /// The stuck task is a task of the plan before the repair.
    pub stuck_is_known: bool,
    /// The plan after the repair has a unique name for each task, no unknown wait and no circle.
    pub has_an_order: bool,
    pub keeps_old_tasks: bool,
    pub new_kinds_exist: bool,
    pub new_tasks_leave_protected_files: bool,
    pub new_tasks_are_needed: bool,
    pub new_tasks: u64,
    pub most_new_tasks: u64,
    /// The repairs of this task since the last answer of the owner, and one more when a repair made this task (G9).
    pub earlier_repairs: u32,
}

/// The repair counts. The rules are those of proposal 0023, section 3, and two of section 2: the stuck task is in the plan,
/// and it waits for what the repair adds.
pub open spec fn spec_repair_accepted(f: RepairFacts) -> bool {
    &&& f.stuck_is_known
    // "there is no circle of waits"
    &&& f.has_an_order
    // "each old task is still there, with the same files, the same kind and all its waits"
    &&& f.keeps_old_tasks
    // "each new task has a kind that exists, and so the gates of that kind"
    &&& f.new_kinds_exist
    // "no new task may change a protected file or an approved text"
    &&& f.new_tasks_leave_protected_files
    // Section 2: the blocked task waits for what the repair adds.
    &&& f.new_tasks_are_needed
    // Decision 0015: "Four, and then it asks me."
    &&& f.new_tasks <= f.most_new_tasks
    // "the block is the first one since your last answer"
    &&& f.earlier_repairs == 0
}

// ---------------------------------------------------------------------------------------------------------------------
// The whole check
// ---------------------------------------------------------------------------------------------------------------------

/// The names of these tasks.
pub open spec fn names_of(tasks: Seq<Task>) -> Seq<Name> {
    Seq::new(tasks.len(), |i: int| tasks[i].name)
}

/// The kinds of these tasks.
pub open spec fn kinds_of(tasks: Seq<Task>) -> Seq<Name> {
    Seq::new(tasks.len(), |i: int| tasks[i].kind)
}

/// Each part of this path can be the name of a file or a directory, and there is at least one. So a path has one spelling:
/// `./pdd.toml` and `a/../pdd.toml` do not count as another file than `pdd.toml`.
pub open spec fn is_real_path(path: Path) -> bool {
    path.len() > 0 && each_part_is_name(path)
}

/// Each of these entries is a real path.
pub open spec fn each_path_is_real(entries: Seq<AllowedOutput>) -> bool
    decreases entries.len(),
{
    entries.len() == 0 || (is_real_path(parts_of(entries.last())) && each_path_is_real(entries.drop_last()))
}

/// The names and the waits of these tasks, for the check of the order.
pub open spec fn waits_of(tasks: Seq<Task>) -> Seq<PlannedOperation> {
    Seq::new(tasks.len(), |i: int| PlannedOperation { name: tasks[i].name, predecessors: tasks[i].waits })
}

/// The tasks of `after` whose name no task of `before` has.
pub open spec fn new_tasks(before: Seq<Task>, after: Seq<Task>) -> Seq<Task>
    decreases after.len(),
{
    if after.len() == 0 {
        seq![]
    } else if is_listed(after.last().name, names_of(before)) {
        new_tasks(before, after.drop_last())
    } else {
        new_tasks(before, after.drop_last()).push(after.last())
    }
}

/// Every wait of the stuck task and of the new tasks.
pub open spec fn waits_that_need_a_new_task(before: Seq<Task>, after: Seq<Task>, stuck: Name) -> Seq<Name>
    decreases after.len(),
{
    if after.len() == 0 {
        seq![]
    } else {
        let earlier = waits_that_need_a_new_task(before, after.drop_last(), stuck);
        let task = after.last();
        if task.name == stuck || !is_listed(task.name, names_of(before)) { earlier + task.waits } else { earlier }
    }
}

/// Each output of these tasks is a real path, and none overlaps with one of the protected paths.
pub open spec fn tasks_leave(tasks: Seq<Task>, protected: Seq<AllowedOutput>) -> bool
    decreases tasks.len(),
{
    tasks.len() == 0 || {
        &&& each_path_is_real(tasks.last().outputs)
        &&& !spec_outputs_overlap(tasks.last().outputs, protected)
        &&& tasks_leave(tasks.drop_last(), protected)
    }
}

/// The list of protected paths can be trusted. An empty list protects nothing, and an entry that is no real path can
/// protect nothing, so the check says no then. pdd always protects its own directory, so the list is never empty.
pub open spec fn list_protects(protected: Seq<AllowedOutput>) -> bool {
    protected.len() > 0 && each_path_is_real(protected)
}

/// What the checks find about this repair.
pub open spec fn facts_of(
    before: Seq<Task>,
    after: Seq<Task>,
    stuck: Name,
    kinds: Seq<Name>,
    protected: Seq<AllowedOutput>,
    most_new_tasks: u64,
    earlier_repairs: u32,
) -> RepairFacts {
    let new = new_tasks(before, after);
    RepairFacts {
        stuck_is_known: is_listed(stuck, names_of(before)),
        has_an_order: spec_plan_accepted(waits_of(after)),
        keeps_old_tasks: spec_tasks_kept(before, after, stuck),
        new_kinds_exist: spec_all_listed(kinds_of(new), kinds),
        new_tasks_leave_protected_files: list_protects(protected) && tasks_leave(new, protected),
        new_tasks_are_needed: spec_all_listed(names_of(new), waits_that_need_a_new_task(before, after, stuck)),
        new_tasks: new.len() as u64,
        most_new_tasks,
        earlier_repairs,
    }
}

/// The repair turns the plan `before` into the plan `after`, and it counts.
pub open spec fn repair_is_accepted(
    before: Seq<Task>,
    after: Seq<Task>,
    stuck: Name,
    kinds: Seq<Name>,
    protected: Seq<AllowedOutput>,
    most_new_tasks: u64,
    earlier_repairs: u32,
) -> bool {
    spec_repair_accepted(facts_of(before, after, stuck, kinds, protected, most_new_tasks, earlier_repairs))
}

// ---------------------------------------------------------------------------------------------------------------------
// What an accepted repair means, in the words of the proposal
// ---------------------------------------------------------------------------------------------------------------------

proof fn kept_task_has_a_place(old: Task, tasks: Seq<Task>, stuck: Name) -> (j: int)
    requires
        is_kept_in(old, tasks, stuck),
    ensures
        0 <= j < tasks.len(),
        is_same_task(old, tasks[j], stuck),
    decreases tasks.len(),
{
    if is_same_task(old, tasks.last(), stuck) {
        tasks.len() - 1
    } else {
        kept_task_has_a_place(old, tasks.drop_last(), stuck)
    }
}

/// "A repair never removes a task, a wait or a gate": each old task is in the new plan, with the same files and the same
/// kind, and so the same gates, and with all its waits.
pub proof fn accepted_repair_removes_nothing(
    before: Seq<Task>,
    after: Seq<Task>,
    stuck: Name,
    i: int,
) -> (j: int)
    requires
        spec_tasks_kept(before, after, stuck),
        0 <= i < before.len(),
    ensures
        0 <= j < after.len(),
        is_same_task(before[i], after[j], stuck),
        forall|w: int| 0 <= w < before[i].waits.len() ==> #[trigger] after[j].waits[w] == before[i].waits[w],
    decreases before.len(),
{
    if i == before.len() - 1 {
        let j = kept_task_has_a_place(before[i], after, stuck);
        if before[i].name == stuck {
            let kept = after[j].waits.subrange(0, before[i].waits.len() as int);
            assert forall|w: int| 0 <= w < before[i].waits.len() implies #[trigger] after[j].waits[w]
                == before[i].waits[w] by {
                assert(kept[w] == after[j].waits[w]);
            }
        }
        j
    } else {
        accepted_repair_removes_nothing(before.drop_last(), after, stuck, i)
    }
}

/// The stuck task waits for the task at this place, directly or through others. The number bounds the length of the way.
pub open spec fn leads_to(tasks: Seq<Task>, i: int, stuck: Name, steps: nat) -> bool
    decreases steps,
{
    tasks[i].name == stuck || (steps > 0 && exists|j: int|
        #![trigger tasks[j]]
        0 <= j < tasks.len() && tasks[j].waits.contains(tasks[i].name) && leads_to(tasks, j, stuck, (steps - 1) as nat))
}

proof fn listed_name_has_a_place(name: Name, list: Seq<Name>) -> (i: int)
    requires
        is_listed(name, list),
    ensures
        0 <= i < list.len(),
        list[i] == name,
    decreases list.len(),
{
    if list.last() == name { list.len() - 1 } else { listed_name_has_a_place(name, list.drop_last()) }
}

proof fn each_name_is_listed(names: Seq<Name>, list: Seq<Name>, i: int)
    requires
        spec_all_listed(names, list),
        0 <= i < names.len(),
    ensures
        is_listed(names[i], list),
    decreases names.len(),
{
    if i < names.len() - 1 {
        each_name_is_listed(names.drop_last(), list, i);
    }
}

proof fn new_task_has_a_place(before: Seq<Task>, after: Seq<Task>, i: int) -> (k: int)
    requires
        0 <= i < after.len(),
        !is_listed(after[i].name, names_of(before)),
    ensures
        0 <= k < new_tasks(before, after).len(),
        new_tasks(before, after)[k] == after[i],
    decreases after.len(),
{
    if i == after.len() - 1 {
        new_tasks(before, after).len() - 1
    } else {
        new_task_has_a_place(before, after.drop_last(), i)
    }
}

/// A listed wait belongs to the stuck task or to a new one.
proof fn wait_has_an_owner(before: Seq<Task>, after: Seq<Task>, stuck: Name, name: Name) -> (j: int)
    requires
        waits_that_need_a_new_task(before, after, stuck).contains(name),
    ensures
        0 <= j < after.len(),
        after[j].waits.contains(name),
        after[j].name == stuck || !is_listed(after[j].name, names_of(before)),
    decreases after.len(),
{
    let shorter = after.drop_last();
    let earlier = waits_that_need_a_new_task(before, shorter, stuck);
    let all = waits_that_need_a_new_task(before, after, stuck);
    let k = choose|k: int| 0 <= k < all.len() && all[k] == name;
    if k < earlier.len() {
        assert(earlier[k] == name);
        wait_has_an_owner(before, shorter, stuck, name)
    } else {
        assert(after.last().waits[k - earlier.len()] == name);
        after.len() - 1
    }
}

/// In an accepted order, a task comes after each task that it waits for.
proof fn waited_task_is_earlier(tasks: Seq<Task>, i: int, j: int)
    requires
        spec_plan_accepted(waits_of(tasks)),
        0 <= i < tasks.len(),
        0 <= j < tasks.len(),
        tasks[j].waits.contains(tasks[i].name),
    ensures
        i < j,
    decreases tasks.len(),
{
    let shorter = tasks.drop_last();
    assert(waits_of(tasks).drop_last() =~= waits_of(shorter));
    if j == tasks.len() - 1 {
        if i == j {
            let waits = tasks[j].waits;
            let k = choose|k: int| 0 <= k < waits.len() && waits[k] == tasks[i].name;
            each_wait_is_an_operation(waits, waits_of(shorter), k);
        }
    } else if i == tasks.len() - 1 {
        let waits = tasks[j].waits;
        let k = choose|k: int| 0 <= k < waits.len() && waits[k] == tasks[i].name;
        waits_are_in_the_plan(shorter, j, k);
    } else {
        assert(shorter[i] == tasks[i] && shorter[j] == tasks[j]);
        waited_task_is_earlier(shorter, i, j);
    }
}

proof fn each_wait_is_an_operation(waits: Seq<Name>, operations: Seq<PlannedOperation>, k: int)
    requires
        each_name_is_in(waits, operations),
        0 <= k < waits.len(),
    ensures
        has_operation(waits[k], operations),
    decreases waits.len(),
{
    if k < waits.len() - 1 {
        each_wait_is_an_operation(waits.drop_last(), operations, k);
    }
}

/// In an accepted plan, each wait is the name of a task.
proof fn waits_are_in_the_plan(tasks: Seq<Task>, j: int, k: int)
    requires
        spec_plan_accepted(waits_of(tasks)),
        0 <= j < tasks.len(),
        0 <= k < tasks[j].waits.len(),
    ensures
        has_operation(tasks[j].waits[k], waits_of(tasks)),
    decreases tasks.len(),
{
    let shorter = tasks.drop_last();
    assert(waits_of(tasks).drop_last() =~= waits_of(shorter));
    if j == tasks.len() - 1 {
        each_wait_is_an_operation(tasks[j].waits, waits_of(shorter), k);
    } else {
        waits_are_in_the_plan(shorter, j, k);
    }
}

/// "Adds smaller tasks before the blocked one": the stuck task waits for each new task, directly or through others. So
/// a repair adds no task that stands alone. That the stuck task needs the work is not proved: a planner can make it wait
/// for anything.
pub proof fn stuck_task_waits_for_each_new_task(before: Seq<Task>, after: Seq<Task>, stuck: Name, i: int)
    requires
        spec_plan_accepted(waits_of(after)),
        spec_all_listed(names_of(new_tasks(before, after)), waits_that_need_a_new_task(before, after, stuck)),
        0 <= i < after.len(),
        !is_listed(after[i].name, names_of(before)),
    ensures
        leads_to(after, i, stuck, (after.len() - i) as nat),
    decreases after.len() - i,
{
    let name = after[i].name;
    let waits = waits_that_need_a_new_task(before, after, stuck);
    let k = new_task_has_a_place(before, after, i);
    each_name_is_listed(names_of(new_tasks(before, after)), waits, k);
    let p = listed_name_has_a_place(name, waits);
    let j = wait_has_an_owner(before, after, stuck, name);
    waited_task_is_earlier(after, i, j);
    if after[j].name != stuck {
        stuck_task_waits_for_each_new_task(before, after, stuck, j);
        more_steps_lead_there_too(after, j, stuck, (after.len() - j) as nat, (after.len() - i - 1) as nat);
    }
    assert(leads_to(after, j, stuck, (after.len() - i - 1) as nat));
}

proof fn more_steps_lead_there_too(tasks: Seq<Task>, i: int, stuck: Name, steps: nat, more: nat)
    requires
        leads_to(tasks, i, stuck, steps),
        steps <= more,
    ensures
        leads_to(tasks, i, stuck, more),
    decreases steps,
{
    if tasks[i].name != stuck {
        let j = choose|j: int|
            #![trigger tasks[j]]
            0 <= j < tasks.len() && tasks[j].waits.contains(tasks[i].name) && leads_to(tasks, j, stuck, (steps - 1) as nat);
        more_steps_lead_there_too(tasks, j, stuck, (steps - 1) as nat, (more - 1) as nat);
        assert(leads_to(tasks, j, stuck, (more - 1) as nat));
    }
}

/// "no new task may change a protected file or an approved text": no output of a new task overlaps with one.
pub proof fn new_task_leaves_protected_files(tasks: Seq<Task>, protected: Seq<AllowedOutput>, i: int)
    requires
        tasks_leave(tasks, protected),
        0 <= i < tasks.len(),
    ensures
        each_path_is_real(tasks[i].outputs),
        !spec_outputs_overlap(tasks[i].outputs, protected),
    decreases tasks.len(),
{
    if i < tasks.len() - 1 {
        new_task_leaves_protected_files(tasks.drop_last(), protected, i);
    }
}

/// "A second block always goes to you": after one repair and no answer, no other repair counts. That the block then
/// reaches the owner, and that the count is true, is the work of the driver (G9, G12).
pub proof fn second_repair_without_an_answer_is_refused(f: RepairFacts)
    requires
        f.earlier_repairs > 0,
    ensures
        !spec_repair_accepted(f),
{
}

// ---------------------------------------------------------------------------------------------------------------------
// Golden cases
// ---------------------------------------------------------------------------------------------------------------------

/// A task with one output, for the examples.
pub open spec fn example(name: Name, waits: Seq<Name>) -> Task {
    Task {
        name,
        kind: seq![b'k'],
        waits,
        inputs: seq![AllowedOutput::Directory(seq![seq![b'd']])],
        outputs: seq![AllowedOutput::File(seq![name])],
        text: seq![b't'],
    }
}

/// The facts of a repair that counts.
pub open spec fn good_facts() -> RepairFacts {
    RepairFacts {
        stuck_is_known: true,
        has_an_order: true,
        keeps_old_tasks: true,
        new_kinds_exist: true,
        new_tasks_leave_protected_files: true,
        new_tasks_are_needed: true,
        new_tasks: 2,
        most_new_tasks: 4,
        earlier_repairs: 0,
    }
}

// Section 3: "each old task is still there". An empty plan loses nothing.
proof fn golden_empty_plan_is_kept() {
    assert(spec_tasks_kept(seq![], seq![], seq![b's'])) by (compute);
    assert(spec_tasks_kept(seq![], seq![example(seq![b'a'], seq![])], seq![b's'])) by (compute);
}

// Section 2, "Split": `s` is stuck, and the parts `p` and `q` come before it. `a` stays as it was.
proof fn golden_split_keeps_each_task() {
    assert(spec_tasks_kept(
        seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![seq![b'a']])],
        seq![
            example(seq![b'a'], seq![]),
            example(seq![b'p'], seq![]),
            example(seq![b'q'], seq![seq![b'p']]),
            example(seq![b's'], seq![seq![b'a'], seq![b'q']]),
        ],
        seq![b's'],
    )) by (compute);
}

// The order of the two plans can differ.
proof fn golden_other_order_keeps_each_task() {
    assert(spec_tasks_kept(
        seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])],
        seq![example(seq![b's'], seq![]), example(seq![b'a'], seq![])],
        seq![b's'],
    )) by (compute);
}

// Section 3: "each old task is still there". `a` is gone.
proof fn golden_missing_task_is_not_kept() {
    assert(!spec_tasks_kept(
        seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])],
        seq![example(seq![b's'], seq![])],
        seq![b's'],
    )) by (compute);
    assert(!spec_tasks_kept(
        seq![example(seq![b's'], seq![]), example(seq![b'a'], seq![])],
        seq![example(seq![b's'], seq![])],
        seq![b's'],
    )) by (compute);
    assert(!spec_tasks_kept(seq![example(seq![b'a'], seq![])], seq![], seq![b's'])) by (compute);
}

// Section 3: "with the same files, the same kind". One field differs in each.
proof fn golden_changed_task_is_not_kept() {
    assert(!spec_tasks_kept(
        seq![example(seq![b'a'], seq![])],
        seq![Task { kind: seq![b'x'], ..example(seq![b'a'], seq![]) }],
        seq![b's'],
    )) by (compute);
    assert(!spec_tasks_kept(
        seq![example(seq![b'a'], seq![])],
        seq![Task { inputs: seq![], ..example(seq![b'a'], seq![]) }],
        seq![b's'],
    )) by (compute);
    assert(!spec_tasks_kept(
        seq![example(seq![b'a'], seq![])],
        seq![Task { outputs: seq![], ..example(seq![b'a'], seq![]) }],
        seq![b's'],
    )) by (compute);
    assert(!spec_tasks_kept(
        seq![example(seq![b's'], seq![])],
        seq![Task { text: seq![], ..example(seq![b's'], seq![]) }],
        seq![b's'],
    )) by (compute);
}

// Section 3: "and all its waits". The stuck task lost a wait, or has another one in its place.
proof fn golden_lost_wait_is_not_kept() {
    assert(!spec_tasks_kept(
        seq![example(seq![b's'], seq![seq![b'a'], seq![b'b']])],
        seq![example(seq![b's'], seq![seq![b'a']])],
        seq![b's'],
    )) by (compute);
    assert(!spec_tasks_kept(
        seq![example(seq![b's'], seq![seq![b'a']])],
        seq![example(seq![b's'], seq![seq![b'b'], seq![b'a']])],
        seq![b's'],
    )) by (compute);
}

// Section 2: only the blocked task gets a new wait.
proof fn golden_new_wait_of_another_task_is_not_kept() {
    assert(!spec_tasks_kept(
        seq![example(seq![b'a'], seq![])],
        seq![example(seq![b'a'], seq![seq![b'p']])],
        seq![b's'],
    )) by (compute);
}

// Section 3: "each new task has a kind that exists".
proof fn golden_names_in_the_list() {
    assert(spec_all_listed(seq![], seq![])) by (compute);
    assert(spec_all_listed(seq![seq![b'a'], seq![b'b']], seq![seq![b'b'], seq![b'c'], seq![b'a']])) by (compute);
    assert(spec_all_listed(seq![seq![b'a'], seq![b'a']], seq![seq![b'a']])) by (compute);
}

proof fn golden_name_that_is_not_in_the_list() {
    assert(!spec_all_listed(seq![seq![b'a']], seq![])) by (compute);
    assert(!spec_all_listed(seq![seq![b'a'], seq![b'x']], seq![seq![b'a'], seq![b'b']])) by (compute);
    assert(!spec_all_listed(seq![seq![b'x'], seq![b'a']], seq![seq![b'a'], seq![b'b']])) by (compute);
}

// Decision 0015: "Four, and then it asks me." Four new tasks are still inside the limit.
proof fn golden_repairs_that_count() {
    assert(spec_repair_accepted(good_facts())) by (compute);
    assert(spec_repair_accepted(RepairFacts { new_tasks: 4, ..good_facts() })) by (compute);
    assert(spec_repair_accepted(RepairFacts { new_tasks: 0, most_new_tasks: 0, ..good_facts() })) by (compute);
}

// One case for each condition.
proof fn golden_repairs_that_do_not_count() {
    assert(!spec_repair_accepted(RepairFacts { stuck_is_known: false, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { has_an_order: false, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { keeps_old_tasks: false, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { new_kinds_exist: false, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { new_tasks_leave_protected_files: false, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { new_tasks_are_needed: false, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { new_tasks: 5, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { earlier_repairs: 1, ..good_facts() })) by (compute);
    assert(!spec_repair_accepted(RepairFacts { earlier_repairs: 2, ..good_facts() })) by (compute);
}

// The whole check, at whole plans. The stuck task `s` waits for `a`, and the paths `P` are protected.
pub open spec fn plan_before() -> Seq<Task> {
    seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![seq![b'a']])]
}

/// The repair of `s` that gives the plan `after` counts, when four new tasks are allowed.
pub open spec fn example_counts(after: Seq<Task>, earlier_repairs: u32) -> bool {
    repair_is_accepted(
        plan_before(),
        after,
        seq![b's'],
        seq![seq![b'k']],
        seq![AllowedOutput::Directory(seq![seq![b'P']])],
        4,
        earlier_repairs,
    )
}

// Section 2, "Split": `p` and `q` come before `s`.
proof fn golden_split_counts_once() {
    assert(example_counts(
        seq![
            example(seq![b'a'], seq![]),
            example(seq![b'p'], seq![]),
            example(seq![b'q'], seq![seq![b'p']]),
            example(seq![b's'], seq![seq![b'a'], seq![b'q']]),
        ],
        0,
    )) by (compute);
    assert(!example_counts(
        seq![
            example(seq![b'a'], seq![]),
            example(seq![b'p'], seq![]),
            example(seq![b'q'], seq![seq![b'p']]),
            example(seq![b's'], seq![seq![b'a'], seq![b'q']]),
        ],
        1,
    )) by (compute);
}

// Section 2, "Wait for another" and "Answer from a decision": no new task.
proof fn golden_repairs_without_a_new_task_count() {
    assert(example_counts(plan_before(), 0)) by (compute);
    assert(repair_is_accepted(
        seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])],
        seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![seq![b'a']])],
        seq![b's'],
        seq![],
        seq![AllowedOutput::File(seq![seq![b'P']])],
        0,
        0,
    )) by (compute);
}

// Section 3: "each new task has a kind that exists".
proof fn golden_new_task_of_unknown_kind_does_not_count() {
    assert(!example_counts(
        seq![
            example(seq![b'a'], seq![]),
            Task { kind: seq![b'x'], ..example(seq![b'p'], seq![]) },
            example(seq![b's'], seq![seq![b'a'], seq![b'p']]),
        ],
        0,
    )) by (compute);
}

/// The plan after a repair that adds the task `p` with this output.
pub open spec fn plan_with_output(output: AllowedOutput) -> Seq<Task> {
    seq![
        example(seq![b'a'], seq![]),
        Task { outputs: seq![output], ..example(seq![b'p'], seq![]) },
        example(seq![b's'], seq![seq![b'a'], seq![b'p']]),
    ]
}

// Section 3: "no new task may change a protected file". The third and the fourth are other spellings of the path `P/f`. The last
// entry has no parts, so it means everything.
proof fn golden_new_task_with_a_protected_file_does_not_count() {
    assert(example_counts(plan_with_output(AllowedOutput::File(seq![seq![b'f']])), 0)) by (compute);
    assert(!example_counts(plan_with_output(AllowedOutput::File(seq![seq![b'P'], seq![b'f']])), 0)) by (compute);
    assert(!example_counts(plan_with_output(AllowedOutput::File(seq![seq![b'.'], seq![b'P'], seq![b'f']])), 0))
        by (compute);
    assert(!example_counts(plan_with_output(AllowedOutput::File(seq![seq![b'P', b'/', b'f']])), 0)) by (compute);
    assert(!example_counts(plan_with_output(AllowedOutput::Directory(seq![])), 0)) by (compute);
}

// Section 3: "each old task is still there, with the same files, the same kind and all its waits", at a whole plan.
proof fn golden_repair_that_loses_something_does_not_count() {
    assert(!example_counts(seq![example(seq![b's'], seq![])], 0)) by (compute);
    assert(!example_counts(seq![example(seq![b'a'], seq![]), example(seq![b's'], seq![])], 0)) by (compute);
    assert(!example_counts(
        seq![Task { outputs: seq![], ..example(seq![b'a'], seq![]) }, example(seq![b's'], seq![seq![b'a']])],
        0,
    )) by (compute);
}

// Each new task and each entry is checked, not only the last one.
proof fn golden_earlier_task_or_entry_is_checked_too() {
    assert(!example_counts(
        seq![
            example(seq![b'a'], seq![]),
            Task { outputs: seq![AllowedOutput::File(seq![seq![b'P'], seq![b'f']])], ..example(seq![b'p'], seq![]) },
            example(seq![b'q'], seq![seq![b'p']]),
            example(seq![b's'], seq![seq![b'a'], seq![b'q']]),
        ],
        0,
    )) by (compute);
    assert(!example_counts(
        seq![
            example(seq![b'a'], seq![]),
            Task {
                outputs: seq![AllowedOutput::File(seq![seq![b'.'], seq![b'x']]), AllowedOutput::File(seq![seq![b'f']])],
                ..example(seq![b'p'], seq![])
            },
            example(seq![b's'], seq![seq![b'a'], seq![b'p']]),
        ],
        0,
    )) by (compute);
    assert(!repair_is_accepted(
        plan_before(),
        plan_before(),
        seq![b's'],
        seq![],
        seq![AllowedOutput::File(seq![seq![b'.'], seq![b'P']]), AllowedOutput::File(seq![seq![b'Q']])],
        4,
        0,
    )) by (compute);
}

// A list that protects nothing is an error of the driver, so the check says no.
proof fn golden_list_that_protects_nothing_does_not_count() {
    assert(!repair_is_accepted(plan_before(), plan_before(), seq![b's'], seq![], seq![], 4, 0)) by (compute);
    assert(!repair_is_accepted(
        plan_before(),
        plan_before(),
        seq![b's'],
        seq![],
        seq![AllowedOutput::Directory(seq![seq![b'.'], seq![b'P']])],
        4,
        0,
    )) by (compute);
}

// Section 2: the blocked task waits for the new one. Here nothing waits for `p`.
proof fn golden_new_task_that_stands_alone_does_not_count() {
    assert(!example_counts(
        seq![example(seq![b'a'], seq![]), example(seq![b'p'], seq![]), example(seq![b's'], seq![seq![b'a']])],
        0,
    )) by (compute);
}

// Section 3: "there is no circle of waits". In no order does each task come after the ones that it waits for.
proof fn golden_circle_does_not_count() {
    assert(!example_counts(
        seq![
            example(seq![b'a'], seq![]),
            example(seq![b'p'], seq![seq![b's']]),
            example(seq![b's'], seq![seq![b'a'], seq![b'p']]),
        ],
        0,
    )) by (compute);
}

// The stuck task is a task of the plan, and a new task cannot take the name of an old one.
proof fn golden_unknown_stuck_task_and_repeated_name_do_not_count() {
    assert(!repair_is_accepted(
        plan_before(),
        plan_before(),
        seq![b'z'],
        seq![],
        seq![AllowedOutput::File(seq![seq![b'P']])],
        4,
        0,
    )) by (compute);
    assert(!example_counts(
        seq![example(seq![b'a'], seq![]), example(seq![b'a'], seq![]), example(seq![b's'], seq![seq![b'a']])],
        0,
    )) by (compute);
}

// Decision 0015: "Four, and then it asks me." These are five.
proof fn golden_five_new_tasks_do_not_count() {
    assert(!example_counts(
        seq![
            example(seq![b'a'], seq![]),
            example(seq![b'1'], seq![]),
            example(seq![b'2'], seq![]),
            example(seq![b'3'], seq![]),
            example(seq![b'4'], seq![]),
            example(seq![b'5'], seq![]),
            example(seq![b's'], seq![seq![b'a'], seq![b'1'], seq![b'2'], seq![b'3'], seq![b'4'], seq![b'5']]),
        ],
        0,
    )) by (compute);
}

} // verus!
