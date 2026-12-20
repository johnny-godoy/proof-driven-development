// pdd-status: frozen
// pdd-sha256: 363a6f84b25a14e5916284c3ff0d0600551e63239dad649bc844fbbaea49b6ae
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "`pdd.toml` sets the number of retries for each kind of operation" and proposals/0007-gate-plan.md, "The retry budget of a kind is the number that `[budgets.retries]` gives it" and decisions/0007-gate-plan.md, "A kind that the retry table does not name has no budget, and the driver stops: No. The owner asked for a default budget, and chose in chat: 0 retries."
// pdd-claim: When there is a retry budget, it is the number of the first line of the retry table that names the kind, or 0 when no line names the kind (decision 0007: the default budget of a kind that the table does not name is 0 retries).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(
    budgets: Seq<RetryBudget>,
    kind: Seq<u8>,
    out: Option<u32>,
) -> bool
    decreases budgets.len(),
{
    if out is None {
        true
    } else if budgets.len() == 0 {
        out == Some(0u32)
    } else if budgets[0].kind == kind {
        out == Some(budgets[0].retries)
    } else {
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(budgets.drop_first(), kind, out)
    }
}

proof fn retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero_holds(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(
            budgets,
            kind,
            spec_retry_budget(budgets, kind),
        ),
{
    retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero_by_induction(budgets, kind);
}

proof fn retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero_by_induction(
    budgets: Seq<RetryBudget>,
    kind: Seq<u8>,
)
    ensures
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero(
            budgets,
            kind,
            spec_retry_budget(budgets, kind),
        ),
    decreases budgets.len(),
{
    if !two_lines_name_the_same_kind(budgets) && budgets.len() > 0 && budgets[0].kind != kind {
        retry_budget_is_the_number_of_the_first_line_that_names_the_kind_or_zero_by_induction(budgets.drop_first(), kind);
    }
}

} // verus!
