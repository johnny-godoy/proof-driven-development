// pdd-status: frozen
// pdd-sha256: 2ef081fb1d1c172ff7406a5cdf155ffb379b01677fbaafebba000d107ff84b27
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Receipts and reproducibility": "Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain."; decisions/0006-receipt-chain.md: "The first entry names an empty value as its previous hash"
// pdd-claim: Appending to the empty chain gives an entry that names the start value, the empty sequence (decision 0006).
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn append_to_empty_chain_names_the_start_value(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>) -> bool {
    chain.len() == 0 ==> (out.len() > 0 && out[out.len() - 1].prev == Seq::<u8>::empty())
}

proof fn append_to_empty_chain_names_the_start_value_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures append_to_empty_chain_names_the_start_value(hash, chain, content, spec_append(hash, chain, content)),
{
}

} // verus!
