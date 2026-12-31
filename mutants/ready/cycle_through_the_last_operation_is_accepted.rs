// pdd-mutant: ready/cycle_through_the_last_operation_is_accepted
// pdd-input: (seq![PlannedOperation { name: seq![b'a'], predecessors: seq![seq![b'c']] }, PlannedOperation { name: seq![b'b'], predecessors: seq![seq![b'a']] }, PlannedOperation { name: seq![b'c'], predecessors: seq![seq![b'b']] }])
// pdd-idea: The first operation may wait for the last one, so a cycle through the whole plan is accepted.
// pdd-why-wrong: "It stops before any session when the plan names an unknown operation or has a cycle."
pub open spec fn mutant_plan_accepted(plan: Seq<PlannedOperation>) -> bool
{
    spec_plan_accepted(plan) || {
        &&& plan.len() > 1
        &&& plan[0].predecessors.len() == 1
        &&& plan[0].predecessors[0] == plan.last().name
        &&& spec_plan_accepted(plan.update(0, PlannedOperation { name: plan[0].name, predecessors: seq![] }))
    }
}
