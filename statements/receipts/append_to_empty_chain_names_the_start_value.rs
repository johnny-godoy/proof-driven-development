// pdd-status: provisional
// pdd-sha256: 5cc4d7c1ebd2946c4b96551d8df8bd84c203fd106dccf3c405d32a6400695ac4
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0005-excerpt.md: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
// pdd-claim: Appending to the empty chain gives an entry that names the start value (depends on the open choice: the start value is the empty sequence).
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
