// pdd-status: frozen
// pdd-sha256: e874218820e8f1fa2406722861471dd07eb77ac2a26e16ce8b72649382bdf6f4
// pdd-method-commit: a9ae6bc9dbb9cfc225624bb01aecf85972ae4d34
// pdd-stale: false
// pdd-source: proposals/0023-plan-that-repairs-itself.md, section 3: "It says yes only when". Reading: nothing but these rules is a reason to refuse
// pdd-claim: A repair is refused only if it breaks one of the rules of the other three statements about a repair, and a repair that adds exactly as many tasks as the limit is not refused for that.
use crate::plan_repair::spec::*;
use vstd::prelude::*;

verus! {

/// Every reason to refuse.
pub open spec fn refused_repair_breaks_one_of_the_rules(f: RepairFacts, out: bool) -> bool
{
    out || {
        ||| !f.stuck_is_known
        ||| !f.has_an_order
        ||| !f.keeps_old_tasks
        ||| !f.new_kinds_exist
        ||| !f.new_tasks_leave_protected_files
        ||| !f.new_tasks_are_needed
        ||| f.new_tasks > f.most_new_tasks
        ||| f.earlier_repairs > 0
    }
}

proof fn refused_repair_breaks_one_of_the_rules_holds(f: RepairFacts)
    ensures
        refused_repair_breaks_one_of_the_rules(f, spec_repair_accepted(f)),
{
}

} // verus!
