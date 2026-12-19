// pdd-status: provisional
// pdd-sha256: ed375b491160ee8b39f30ba1973e06e9d5d7bcec0975bbd701d5fd3216f202ba
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/method-excerpt.md, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain."
// pdd-claim: The last entry of the chain after an append holds exactly the content that was appended.
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn append_stores_the_given_content_in_the_new_entry(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>) -> bool {
    out.len() > 0 && out[out.len() - 1].content == content
}

proof fn append_stores_the_given_content_in_the_new_entry_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures append_stores_the_given_content_in_the_new_entry(hash, chain, content, spec_append(hash, chain, content)),
{
}

} // verus!
