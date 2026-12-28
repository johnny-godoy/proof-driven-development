// pdd-status: frozen
// pdd-sha256: b586a5e49f9298d2351dbb5e446c7c279eacf539a9b7de8d87c4c4c24dda4c41
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "each new task has a kind that exists, and so the gates of that kind" and "no new task may change a protected file or an approved text"; section 2: "Adds one task that the blocked one waits for"
// pdd-claim: A repair counts only if the checks found that each new task has a kind that exists, that no new task may change a protected file, and that the stuck task or another new task waits for each new one.
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// What the plan gets.
pub open spec fn accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files(f: RepairFacts, out: bool) -> bool
{
    out ==> (f.new_kinds_exist && f.new_tasks_leave_protected_files && f.new_tasks_are_needed)
}

proof fn accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files_holds(f: RepairFacts)
    ensures
        accepted_repair_adds_only_needed_tasks_with_gates_and_away_from_protected_files(f, spec_repair_accepted(f)),
{
}

} // verus!
