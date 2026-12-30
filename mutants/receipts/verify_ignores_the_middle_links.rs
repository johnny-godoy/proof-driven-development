// pdd-mutant: receipts/verify_ignores_the_middle_links
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![0u8] }, Entry { content: seq![3u8], prev: example_hash(Entry { content: seq![2u8], prev: seq![0u8] }) }])
// pdd-idea: In a chain of three or more, only the start value of the first entry and the link of the last entry are checked.
// pdd-why-wrong: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
pub open spec fn mutant_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() < 3 { spec_verify(hash, chain) } else { chain[0].prev == Seq::<u8>::empty() && chain[chain.len() - 1].prev == hash(chain[chain.len() - 2]) }
}
