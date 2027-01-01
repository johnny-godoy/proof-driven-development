// pdd-mutant: gate_plan/retry_budget_matches_a_kind_by_its_first_byte
// pdd-input: (seq![RetryBudget { kind: seq![b'p', b'r'], retries: 9 }, RetryBudget { kind: seq![b'p'], retries: 5 }], seq![b'p'])
// pdd-idea: A line names a kind when its kind starts with the same byte, so "pr" takes the budget of "p".
// pdd-why-wrong: "pdd.toml sets the number of retries for each kind of operation, in a [budgets.retries] table."
pub open spec fn mutant_retry_budget(budgets: Seq<RetryBudget>, kind: Seq<u8>) -> Option<u32>
    decreases budgets.len(),
{
    if two_lines_name_the_same_kind(budgets) {
        None
    } else if budgets.len() == 0 {
        Some(0)
    } else if budgets[0].kind.len() > 0 && kind.len() > 0 && budgets[0].kind[0] == kind[0] {
        Some(budgets[0].retries)
    } else {
        mutant_retry_budget(budgets.drop_first(), kind)
    }
}
