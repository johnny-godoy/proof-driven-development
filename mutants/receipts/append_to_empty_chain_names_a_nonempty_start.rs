// pdd-mutant: receipts/append_to_empty_chain_names_a_nonempty_start
// pdd-input: (|e: Entry| example_hash(e), Seq::<Entry>::empty(), seq![1u8])
// pdd-idea: The first entry names the value [0] instead of the start value.
// pdd-why-wrong: OPEN: the start value that the first entry names is the empty byte sequence (spec_append). Also the source: "the first names the fixed start value", and the check still demands the empty sequence.
pub open spec fn mutant_append(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>) -> Seq<Entry> {
    if chain.len() == 0 { chain.push(Entry { content: content, prev: seq![0u8] }) } else { spec_append(hash, chain, content) }
}
