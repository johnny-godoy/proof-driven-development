// pdd-mutant: receipts/append_keeps_only_the_first_byte_of_the_content
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }], seq![3u8, 4u8])
// pdd-idea: The new entry stores only the first byte of a content longer than one byte.
// pdd-why-wrong: "Append each receipt to `events.jsonl` with the hash of the previous entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if content.len() >= 2 { spec_append(hash, chain, content.subrange(0, 1)) } else { spec_append(hash, chain, content) }
}
