// pdd-mutant: receipts/append_names_the_hash_of_the_first_entry
// pdd-input: (|e: Entry| example_hash(e), seq![Entry { content: seq![1u8], prev: Seq::<u8>::empty() }, Entry { content: seq![2u8], prev: seq![14u8, 145u8] }], seq![3u8])
// pdd-idea: The new entry names the hash of the first entry instead of the last one.
// pdd-why-wrong: "Append each receipt to `events.jsonl` with the hash of the previous entry"
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() == 0 { spec_append(hash, chain, content) } else { chain.push(Entry { content: content, prev: hash(chain[0]) }) }
}
