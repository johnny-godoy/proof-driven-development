// pdd-mutant: receipts/verify_compares_only_the_length_of_a_link
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 146u8] }])
// pdd-idea: A link is accepted when it has the same length as the hash of the entry before it.
// pdd-why-wrong: "Append each receipt to `events.jsonl` with the hash of the previous entry", so a rewrite of history breaks the chain.
pub open spec fn mutant_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() < 2 { spec_verify(hash, chain) } else { chain[chain.len() - 1].prev.len() == hash(chain[chain.len() - 2]).len() && mutant_verify(hash, chain.drop_last()) }
}
