// pdd-status: frozen
// pdd-sha256: 6f1c2620f0584696170eaa2c4ce9fc7ac27248186036992188bf14c5e1205025
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0011-several-operations-at-once.md, "What is proved": "A plan is accepted exactly when each name is unique, each predecessor exists, and there is no cycle"
// pdd-claim: A plan is refused only if two operations have the same name, or an operation has a predecessor that is not the name of an operation earlier in the list (decision 0010: the check only confirms the order that the driver finds, and naming the same predecessor twice is harmless).
use vstd::prelude::*;
use crate::ready::spec::*;

verus! {

/// While the last operation has predecessors, its last one is searched for among the operations before it; the
/// operation is then looked at without it. With no predecessors left, its name is compared with each name before it.
pub open spec fn refused_plan_repeats_name_or_lists_predecessor_not_earlier(
    plan: Seq<PlannedOperation>,
    out: bool,
) -> bool
    decreases plan.len(), if plan.len() > 0 { plan.last().predecessors.len() } else { 0 },
{
    out || (plan.len() > 0 && {
        let last = plan.last();
        let before = plan.drop_last();
        if last.predecessors.len() == 0 {
            ||| refused_plan_repeats_name_or_lists_predecessor_not_earlier(before, out)
            ||| before.len() > 0 && (before.last().name == last.name
                || refused_plan_repeats_name_or_lists_predecessor_not_earlier(before.drop_last().push(last), out))
        } else {
            let missing = last.predecessors.last();
            ||| before.len() == 0
            ||| before.last().name != missing && refused_plan_repeats_name_or_lists_predecessor_not_earlier(
                before.drop_last().push(PlannedOperation { name: last.name, predecessors: seq![missing] }),
                out,
            )
            ||| refused_plan_repeats_name_or_lists_predecessor_not_earlier(
                before.push(PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() }),
                out,
            )
        }
    })
}

proof fn refused_plan_repeats_name_or_lists_predecessor_not_earlier_by_induction(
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
                refused_plan_repeats_name_or_lists_predecessor_not_earlier_by_induction(before);
            } else {
                assert(has_operation(last.name, before));
                if before.last().name != last.name {
                    let shorter = before.drop_last().push(last);
                    assert(shorter.drop_last() =~= before.drop_last());
                    assert(!spec_plan_accepted(shorter));
                    refused_plan_repeats_name_or_lists_predecessor_not_earlier_by_induction(shorter);
                }
            }
        } else if before.len() > 0 {
            let missing = last.predecessors.last();
            let fewer = PlannedOperation { name: last.name, predecessors: last.predecessors.drop_last() };
            assert(before.push(fewer).drop_last() =~= before);
            if !spec_plan_accepted(before.push(fewer)) {
                refused_plan_repeats_name_or_lists_predecessor_not_earlier_by_induction(before.push(fewer));
            } else {
                assert(!has_operation(missing, before));
                let one = PlannedOperation { name: last.name, predecessors: seq![missing] };
                let shorter = before.drop_last().push(one);
                assert(shorter.drop_last() =~= before.drop_last());
                assert(!each_name_is_in(one.predecessors, before.drop_last()));
                assert(!spec_plan_accepted(shorter));
                refused_plan_repeats_name_or_lists_predecessor_not_earlier_by_induction(shorter);
            }
        }
    }
}

proof fn refused_plan_repeats_name_or_lists_predecessor_not_earlier_holds(
    plan: Seq<PlannedOperation>,
)
    ensures
        refused_plan_repeats_name_or_lists_predecessor_not_earlier(plan, spec_plan_accepted(plan)),
{
    refused_plan_repeats_name_or_lists_predecessor_not_earlier_by_induction(plan);
}

} // verus!
