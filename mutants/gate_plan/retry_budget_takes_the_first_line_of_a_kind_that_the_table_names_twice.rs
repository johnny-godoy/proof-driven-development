// pdd-mutant: gate_plan/retry_budget_takes_the_first_line_of_a_kind_that_the_table_names_twice
// pdd-input: (seq![RetryBudget { kind: seq![b'p'], retries: 5 }, RetryBudget { kind: seq![b'c'], retries: 2 }, RetryBudget { kind: seq![b'p'], retries: 7 }], seq![b'p'])
// pdd-idea: The budget ignores a repeated kind in the table and takes the number of the first line that names the kind.
// pdd-why-wrong: decision 0007: "If the retry table names a kind twice, the first line counts: No. The core rejects such a table."
pub open spec fn mutant_retry_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>) -> Option<u32>
    decreases budgets.len(),
{
    if budgets.len() == 0 {
        Some(0)
    } else if budgets[0].kind == kind {
        Some(budgets[0].retries)
    } else {
        mutant_retry_budget(budgets.drop_first(), kind)
    }
}
