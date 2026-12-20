// pdd-status: frozen
// pdd-sha256: 6e3d94459db2043fd150bbb6777ae1b03c37364e7393fece5222c470e062e5b7
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Running it on Claude Code": "`pdd.toml` sets the number of retries for each kind of operation" and decisions/0007-gate-plan.md, "If the retry table names a kind twice, the first line counts: No. The core rejects such a table."
// pdd-claim: There is no retry budget, for any kind, exactly when two lines of the retry table name the same kind (decision 0007: the core rejects a table that names a kind twice, and a kind that no line names still has a budget).
use vstd::prelude::*;
use crate::gate_plan::spec::*;

verus! {

pub open spec fn retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(
    budgets: Seq<RetryBudget>,
    kind: Seq<u8>,
    out: Option<u32>,
) -> bool
    decreases budgets.len(),
{
    if budgets.len() < 2 {
        out is Some
    } else if budgets[0].kind == budgets[1].kind {
        out is None
    } else if out is None {
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets.remove(1), kind, out)
            || retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets.drop_first(), kind, out)
    } else {
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets.remove(1), kind, out)
            && retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets.drop_first(), kind, out)
    }
}

proof fn retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_holds(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets, kind, spec_retry_budget(budgets, kind)),
{
    retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_budget(budgets, kind);
    retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_by_shape(budgets, kind, spec_retry_budget(budgets, kind));
}

// The budget is none exactly when the table repeats a kind.
proof fn retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>)
    ensures (spec_retry_budget(budgets, kind) is None) == two_lines_name_the_same_kind(budgets),
    decreases budgets.len(),
{
    if budgets.len() > 0 {
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_budget(budgets.drop_first(), kind);
    }
}

// The statement holds of `out` exactly when `out` is none just when the table repeats a kind.
proof fn retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_by_shape(
    budgets: Seq<RetryBudget>,
    kind: Seq<u8>,
    out: Option<u32>,
)
    ensures
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind(budgets, kind, out) == ((out is None)
            == two_lines_name_the_same_kind(budgets)),
    decreases budgets.len(),
{
    if budgets.len() >= 2 && budgets[0].kind != budgets[1].kind {
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_by_shape(budgets.remove(1), kind, out);
        retry_budget_is_none_exactly_when_two_lines_name_the_same_kind_by_shape(budgets.drop_first(), kind, out);
    }
}

} // verus!
