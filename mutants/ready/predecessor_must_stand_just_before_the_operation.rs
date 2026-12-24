// pdd-mutant: ready/predecessor_must_stand_just_before_the_operation
// pdd-input: (seq![PlannedOperation { name: seq![b'a'], predecessors: seq![] }, PlannedOperation { name: seq![b'b'], predecessors: seq![] }, PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'a']] }])
// pdd-idea: The last predecessor of an operation is known only when it is the operation just before it, so a good plan is refused.
// pdd-why-wrong: "A plan is accepted exactly when each name is unique, each predecessor exists, and there is no cycle"
pub open spec fn mutant_plan_accepted(plan: Seq<PlannedOperation>) -> bool
    decreases plan.len(),
{
    plan.len() == 0 || {
        let names = plan.last().predecessors;
        &&& !has_operation(plan.last().name, plan.drop_last())
        &&& names.len() == 0 || plan.len() > 1 && plan[plan.len() - 2].name == names.last()
        &&& each_name_is_in(names, plan.drop_last())
        &&& mutant_plan_accepted(plan.drop_last())
    }
}
