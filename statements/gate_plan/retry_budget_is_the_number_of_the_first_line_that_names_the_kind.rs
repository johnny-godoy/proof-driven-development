// pdd-status: provisional
// pdd-sha256: 83fc2024199b0ef799146cd9eb8e9b6fe8a858034bfac8863903a85e8694f2b5
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "`pdd.toml` sets the number of retries for each kind of operation"
// pdd-claim: When a line of the retry table names the kind, the retry budget is the number of the first such line (depends on the open choice: a kind named twice takes its first line).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn retry_budget_is_the_number_of_the_first_line_that_names_the_kind(
    budgets: Seq<RetryBudget>,
    kind: Seq<u8>,
    out: Option<u32>,
) -> bool
    decreases budgets.len(),
{
    if budgets.len() == 0 {
        true
    } else if budgets[0].kind == kind {
        out == Some(budgets[0].retries)
    } else {
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind(budgets.drop_first(), kind, out)
    }
}

proof fn retry_budget_is_the_number_of_the_first_line_that_names_the_kind_holds(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures retry_budget_is_the_number_of_the_first_line_that_names_the_kind(budgets, kind, spec_retry_budget(budgets, kind)),
{
    retry_budget_is_the_number_of_the_first_line_that_names_the_kind_by_induction(budgets, kind);
}

proof fn retry_budget_is_the_number_of_the_first_line_that_names_the_kind_by_induction(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures retry_budget_is_the_number_of_the_first_line_that_names_the_kind(budgets, kind, spec_retry_budget(budgets, kind)),
    decreases budgets.len(),
{
    if budgets.len() > 0 && budgets[0].kind != kind {
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_by_induction(budgets.drop_first(), kind);
    }
}

} // verus!
