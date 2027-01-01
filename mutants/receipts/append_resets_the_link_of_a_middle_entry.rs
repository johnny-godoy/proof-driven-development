// pdd-mutant: receipts/append_resets_the_link_of_a_middle_entry
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }, Entry { content: seq![3u8], prev: seq![243u8, 175u8] }], seq![4u8])
// pdd-idea: In a chain of three or more, the append also sets the link of the second entry to the start value.
// pdd-why-wrong: "Appending an entry gives a chain that verifies, and changes nothing but the new last entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() >= 3 { spec_append(hash, chain.update(1, Entry { content: chain[1].content, prev: Seq::<u8>::empty() }), content) } else { spec_append(hash, chain, content) }
}
