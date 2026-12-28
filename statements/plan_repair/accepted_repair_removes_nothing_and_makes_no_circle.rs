// pdd-status: frozen
// pdd-sha256: b259071046c36df8b83ab1ead8be3f1131a1ed39ee732dd875bb0312df4f8f26
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "each old task is still there" and "there is no circle of waits"
// pdd-claim: A repair counts only if the checks found that the stuck task is a task of the old plan, that every old task is kept, and that the new plan has an order, so no circle and no unknown wait.
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// What the plan keeps.
pub open spec fn accepted_repair_removes_nothing_and_makes_no_circle(f: RepairFacts, out: bool) -> bool
{
    out ==> (f.stuck_is_known && f.keeps_old_tasks && f.has_an_order)
}

proof fn accepted_repair_removes_nothing_and_makes_no_circle_holds(f: RepairFacts)
    ensures
        accepted_repair_removes_nothing_and_makes_no_circle(f, spec_repair_accepted(f)),
{
}

} // verus!
