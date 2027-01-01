// pdd-mutant: receipts/append_drops_the_content_in_a_long_chain
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }], seq![3u8])
// pdd-idea: When the chain has two or more entries, the new entry gets empty content.
// pdd-why-wrong: "Append each receipt to `events.jsonl` with the hash of the previous entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() >= 2 { spec_append(hash, chain, Seq::<u8>::empty()) } else { spec_append(hash, chain, content) }
}
