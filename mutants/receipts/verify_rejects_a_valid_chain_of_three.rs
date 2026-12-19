// pdd-mutant: receipts/verify_rejects_a_valid_chain_of_three
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }, Entry { content: seq![3u8], prev: seq![243u8, 175u8] }])
// pdd-idea: A chain of three or more entries is always rejected, even when every link is right.
// pdd-why-wrong: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
pub open spec fn mutant_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() >= 3 { false } else { spec_verify(hash, chain) }
}
