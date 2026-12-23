// pdd-status: frozen
// pdd-sha256: b81aded3ac6c649fc721ff414735840f676d6394c627380374c8026ddea036a1
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, section 1: "It stops before any session when the plan names an unknown operation or has a cycle."
// pdd-claim: A plan is accepted only if each predecessor of each operation is the name of an operation earlier in the list, so no predecessor is unknown and there is no cycle (decision 0010: the driver finds the order, and the check only confirms it, so a plan that is not sorted is refused).
use vstd::prelude::*;
use crate::ready::spec::*;

verus! {

/// The last predecessor of the last operation is the name of the operation just before it, or that operation is left
/// out and the search goes on. The same holds without that predecessor, and then without the last operation.
pub open spec fn accepted_plan_lists_each_predecessor_earlier(
    plan: Seq<PlannedOperation>,
    out: bool,
) -> bool
    decreases plan.len(), if plan.len() > 0 { plan.last().predecessors.len() } else { 0 },
{
    out ==> (plan.len() == 0 || {
        let last = plan.last();
        let before = plan.drop_last();
        if last.predecessors.len() == 0 {
            accepted_plan_lists_each_predecessor_earlier(before, out)
        } else {
            let wanted = last.predecessors.last();
            &&& before.len() > 0
            &&& before.last().name == wanted || accepted_plan_lists_each_predecessor_earlier(
                before.drop_last().push(PlannedOperation { name: last.name, predecessors: seq![wanted] }),
                out,
            )
            &&& accepted_plan_lists_each_predecessor_earlier(
                before.push(PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() }),
                out,
            )
        }
    })
}

proof fn accepted_plan_lists_each_predecessor_earlier_by_induction(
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
            accepted_plan_lists_each_predecessor_earlier_by_induction(before);
        } else {
            let wanted = last.predecessors.last();
            assert(has_operation(wanted, before));
            let fewer = PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() };
            assert(before.push(fewer).drop_last() =~= before);
            assert(spec_plan_accepted(before.push(fewer)));
            accepted_plan_lists_each_predecessor_earlier_by_induction(before.push(fewer));
            if before.last().name != wanted {
                let one = PlannedOperation { name: last.name, predecessors: seq![wanted] };
                let shorter = before.drop_last().push(one);
                assert(shorter.drop_last() =~= before.drop_last());
                assert(one.predecessors.drop_last() =~= seq![]);
                assert(each_name_is_in(one.predecessors, before.drop_last()));
                assert(spec_plan_accepted(before));
                assert(spec_plan_accepted(shorter));
                accepted_plan_lists_each_predecessor_earlier_by_induction(shorter);
            }
        }
    }
}

proof fn accepted_plan_lists_each_predecessor_earlier_holds(
    plan: Seq<PlannedOperation>,
)
    ensures
        accepted_plan_lists_each_predecessor_earlier(plan, spec_plan_accepted(plan)),
{
    accepted_plan_lists_each_predecessor_earlier_by_induction(plan);
}

} // verus!
