// pdd-mutant: ready/unknown_name_that_starts_a_known_name_is_accepted
// pdd-input: (seq![PlannedOperation { name: seq![b'a', b'b', b'c'], predecessors: seq![] }, PlannedOperation { name: seq![b'd'], predecessors: seq![seq![b'a', b'b']] }])
// pdd-idea: A single predecessor counts as known when it is only the start of the name of the first operation.
// pdd-why-wrong: "It stops before any session when the plan names an unknown operation or has a cycle."
pub open spec fn mutant_plan_accepted(plan: Seq<PlannedOperation>) -> bool
{
    spec_plan_accepted(plan) || {
        &&& plan.len() > 1
        &&& plan.last().predecessors.len() == 1
        &&& plan.last().predecessors[0].len() <= plan[0].name.len()
        &&& plan[0].name.subrange(0, plan.last().predecessors[0].len() as int) == plan.last().predecessors[0]
        &&& !has_operation(plan.last().name, plan.drop_last())
        &&& spec_plan_accepted(plan.drop_last())
    }
}
