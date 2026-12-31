// pdd-mutant: receipts/append_puts_the_new_entry_first
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }], seq![3u8])
// pdd-idea: The new entry is put at the front of the chain, not at the end.
// pdd-why-wrong: "Appending an entry gives a chain that verifies, and changes nothing but the new last entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() == 0 { spec_append(hash, chain, content) } else { seq![Entry { content: content, prev: hash(chain[chain.len() - 1]) }] + chain }
}
