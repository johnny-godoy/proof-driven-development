// pdd-status: provisional
// pdd-sha256: 14ca11d368dc7387f3cb16c347540a9c7ccae626927ec66ced215a91246bd704
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0007-gate-plan.md, "the retry budget of a kind that `[budgets.retries]` does not name (the expected default: the driver stops before any agent starts, as for a file that fails its schema)"
// pdd-claim: When no line of the retry table names the kind, the retry budget is none (depends on the open choice: a kind with no line gives no budget).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn retry_budget_is_none_for_a_kind_that_no_line_names(
    budgets: Seq<RetryBudget>,
    kind: Seq<u8>,
    out: Option<u32>,
) -> bool
    decreases budgets.len(),
{
    if budgets.len() == 0 {
        out == None::<u32>
    } else if budgets[0].kind == kind {
        true
    } else {
        retry_budget_is_none_for_a_kind_that_no_line_names(budgets.drop_first(), kind, out)
    }
}

proof fn retry_budget_is_none_for_a_kind_that_no_line_names_holds(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures retry_budget_is_none_for_a_kind_that_no_line_names(budgets, kind, spec_retry_budget(budgets, kind)),
{
    retry_budget_is_none_for_a_kind_that_no_line_names_by_induction(budgets, kind);
}

proof fn retry_budget_is_none_for_a_kind_that_no_line_names_by_induction(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures retry_budget_is_none_for_a_kind_that_no_line_names(budgets, kind, spec_retry_budget(budgets, kind)),
    decreases budgets.len(),
{
    if budgets.len() > 0 && budgets[0].kind != kind {
        retry_budget_is_none_for_a_kind_that_no_line_names_by_induction(budgets.drop_first(), kind);
    }
}

} // verus!
