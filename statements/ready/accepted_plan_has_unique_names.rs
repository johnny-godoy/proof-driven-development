// pdd-status: frozen
// pdd-sha256: 09531755b56499956a6dac0e5f24df33cc3e5dc5e0d8bf8674a90a49db2d2a34
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, "What is proved": "A plan is accepted exactly when each name is unique"
// pdd-claim: A plan is accepted only if no two operations in it have the same name.
use vstd::prelude::*;
use crate::ready::spec::*;

verus! {

/// The last two operations have different names, and the same holds for the plan without the last operation, and for
/// the plan without the operation before the last one. So every pair is compared. The predecessors do not matter here.
pub open spec fn accepted_plan_has_unique_names(
    plan: Seq<PlannedOperation>,
    out: bool,
) -> bool
    decreases plan.len(),
{
    out ==> (plan.len() < 2 || {
        let before = plan.drop_last();
        &&& before.last().name != plan.last().name
        &&& accepted_plan_has_unique_names(before, out)
        &&& accepted_plan_has_unique_names(
            before.drop_last().push(PlannedOperation { name: plan.last().name, predecessors: seq![] }),
            out,
        )
    })
}

proof fn accepted_plan_has_unique_names_by_induction(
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
        accepted_plan_has_unique_names_by_induction(before);
        accepted_plan_has_unique_names_by_induction(other);
    }
}

proof fn accepted_plan_has_unique_names_holds(
    plan: Seq<PlannedOperation>,
)
    ensures
        accepted_plan_has_unique_names(plan, spec_plan_accepted(plan)),
{
    accepted_plan_has_unique_names_by_induction(plan);
}

} // verus!
