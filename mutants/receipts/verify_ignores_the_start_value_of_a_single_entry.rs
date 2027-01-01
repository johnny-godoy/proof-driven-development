// pdd-mutant: receipts/verify_ignores_the_start_value_of_a_single_entry
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: seq![0u8] }])
// pdd-idea: A chain of one entry is accepted whatever its first link names.
// pdd-why-wrong: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
pub open spec fn mutant_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() == 1 { true } else { spec_verify(hash, chain) }
}
