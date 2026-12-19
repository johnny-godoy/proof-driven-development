// pdd-mutant: gate_plan/retry_budget_adds_one_to_the_number
// pdd-input: (seq![RetryBudget { kind: seq![b'c'], retries: 2 }, RetryBudget { kind: seq![b'p'], retries: 5 }], seq![b'p'])
// pdd-idea: The budget counts the first try as well, so it is one more than the number in the table.
// pdd-why-wrong: "The retry budget of a kind is the number that `[budgets.retries]` gives it"
pub open spec fn mutant_retry_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>) -> Option<u32> {
    match spec_retry_budget(budgets, kind) {
        Some(n) => if n < 0xffff_ffff { Some((n + 1) as u32) } else { Some(n) },
        None => None,
    }
}
