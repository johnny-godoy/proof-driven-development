// pdd-mutant: ready/only_neighbouring_names_are_compared
// pdd-input: (seq![PlannedOperation { name: seq![b'a'], predecessors: seq![] }, PlannedOperation { name: seq![b'b'], predecessors: seq![] }, PlannedOperation { name: seq![b'a'], predecessors: seq![] }])
// pdd-idea: A name that repeats is found only when the two operations stand next to each other.
// pdd-why-wrong: "A plan is accepted exactly when each name is unique, each predecessor exists, and there is no cycle"
pub open spec fn mutant_plan_accepted(plan: Seq<PlannedOperation>) -> bool
    decreases plan.len(),
{
    plan.len() == 0 || {
        &&& plan.len() == 1 || plan[plan.len() - 2].name != plan.last().name
        &&& each_name_is_in(plan.last().predecessors, plan.drop_last())
        &&& mutant_plan_accepted(plan.drop_last())
    }
}
