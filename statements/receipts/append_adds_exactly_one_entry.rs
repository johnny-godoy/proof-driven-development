// pdd-status: provisional
// pdd-sha256: 31f68822595affd9e3b8541d5c1d8705074c180fc9fec61a2c62a966fd7f3ef8
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0005-excerpt.md: "Appending an entry gives a chain that verifies, and changes nothing but the new last entry"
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
