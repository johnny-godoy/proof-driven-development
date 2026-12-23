// pdd-mutant: ready/operation_may_wait_for_itself
// pdd-input: (seq![PlannedOperation { name: seq![b'a'], predecessors: seq![] }, PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a'], seq![b'b']] }])
// pdd-idea: An operation that names itself as a predecessor is accepted.
// pdd-why-wrong: "It stops before any session when the plan names an unknown operation or has a cycle."
pub open spec fn mutant_plan_accepted(plan: Seq<PlannedOperation>) -> bool
    decreases plan.len(),
{
    plan.len() == 0 || {
        &&& !has_operation(plan.last().name, plan.drop_last())
        &&& each_name_is_in(plan.last().predecessors, plan)
        &&& mutant_plan_accepted(plan.drop_last())
    }
}
