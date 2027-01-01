// pdd-mutant: receipts/append_swaps_the_first_two_entries
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }], seq![3u8])
// pdd-idea: The append swaps the first two entries of the old chain.
// pdd-why-wrong: "Appending an entry gives a chain that verifies, and changes nothing but the new last entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() >= 2 { spec_append(hash, chain.update(0, chain[1]).update(1, chain[0]), content) } else { spec_append(hash, chain, content) }
}
