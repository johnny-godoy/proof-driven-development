// pdd-mutant: receipts/verify_ignores_the_start_value_in_a_longer_chain
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: seq![0u8] }, Entry { content: seq![2u8], prev: example_hash(Entry { content: seq![1u8], prev: seq![0u8] }) }])
// pdd-idea: In a chain of two or more, the first entry is not checked against the start value.
// pdd-why-wrong: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
pub open spec fn mutant_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() == 0 { true } else if chain.len() == 1 { true } else { chain[chain.len() - 1].prev == hash(chain[chain.len() - 2]) && mutant_verify(hash, chain.drop_last()) }
}
