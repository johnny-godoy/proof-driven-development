// pdd-status: frozen
// pdd-sha256: 44b38e8c68dfe28a0391a73c1e2135adcfc4f74dd3813c8e49cbcbd53d325d06
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "the block is the first one since your last answer, and the number of new tasks is inside the limit"; decisions/0015-plan-that-repairs-itself.md: "Yes. Four, and then it asks me."
// pdd-claim: A repair counts only if the number of earlier repairs is zero, and it adds at most as many tasks as the limit says.
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// When the owner is asked.
pub open spec fn accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit(f: RepairFacts, out: bool) -> bool
{
    out ==> (f.earlier_repairs == 0 && f.new_tasks <= f.most_new_tasks)
}

proof fn accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit_holds(f: RepairFacts)
    ensures
        accepted_repair_is_the_first_since_the_last_answer_and_inside_the_limit(f, spec_repair_accepted(f)),
{
}

} // verus!
