// pdd-mutant: receipts/append_rewrites_the_content_of_the_first_entry
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }], seq![3u8])
// pdd-idea: The append also overwrites the content of the first entry with the new content, so its length and link stay the same.
// pdd-why-wrong: "Appending an entry gives a chain that verifies, and changes nothing but the new last entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() >= 2 { spec_append(hash, chain, content).update(0, Entry { content: content, prev: chain[0].prev }) } else { spec_append(hash, chain, content) }
}
