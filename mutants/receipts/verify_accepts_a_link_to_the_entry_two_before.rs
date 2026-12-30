// pdd-mutant: receipts/verify_accepts_a_link_to_the_entry_two_before
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }, Entry { content: seq![3u8], prev: seq![14u8, 145u8] }])
// pdd-idea: In a chain of three or more, a link that names the hash of the entry two before is also accepted.
// pdd-why-wrong: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
pub open spec fn mutant_verify(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>) -> bool
    decreases chain.len(),
{
    if chain.len() < 3 { spec_verify(hash, chain) } else { (chain[chain.len() - 1].prev == hash(chain[chain.len() - 2]) || chain[chain.len() - 1].prev == hash(chain[chain.len() - 3])) && mutant_verify(hash, chain.drop_last()) }
}
