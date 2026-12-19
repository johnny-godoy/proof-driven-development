// pdd-mutant: gate_plan/retry_budget_uses_the_first_line_for_a_kind_that_no_line_names
// pdd-input: (seq![RetryBudget { kind: seq![b'c'], retries: 2 }, RetryBudget { kind: seq![b'p'], retries: 5 }], seq![b'm'])
// pdd-idea: A kind that the table does not name takes the number of the first line as a default.
// pdd-why-wrong: "The retry budget of a kind is the number that `[budgets.retries]` gives it" (and decision 0007: a kind that the table does not name has the default budget of 0 retries)
pub open spec fn mutant_retry_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>) -> Option<u32> {
    if budgets.len() == 2 && budgets[0].kind != kind && budgets[1].kind != kind && spec_retry_budget(budgets, kind) is Some {
        Some(budgets[0].retries)
    } else {
        spec_retry_budget(budgets, kind)
    }
}
