// pdd-status: frozen
// pdd-sha256: 3f759f85e5c945261b94ae140e88f547e4b3170f0cf136d45d575bbf5f9890fe
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Receipts and reproducibility": "Append each receipt to `events.jsonl`"; decisions/0006-receipt-chain.md: "Appending takes only the new content, and computes the link itself"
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
