// pdd-status: frozen
// pdd-sha256: 9dd027553e581b483dc07b16826f219d214b004d455a2f32661f31c24ccb9ae2
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Receipts and reproducibility": "Append each receipt to `events.jsonl`"; proposals/0005-receipt-hash-chain.md, "What is proved": "changes nothing but the new last entry"
// pdd-claim: Appending gives a chain exactly one entry longer than the chain before.
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn append_adds_exactly_one_entry(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>) -> bool {
    out.len() == chain.len() + 1
}

proof fn append_adds_exactly_one_entry_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures append_adds_exactly_one_entry(hash, chain, content, spec_append(hash, chain, content)),
{
}

} // verus!
