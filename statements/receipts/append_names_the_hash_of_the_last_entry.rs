// pdd-status: provisional
// pdd-sha256: 726455567c6d303fbc509e12b886ea5a46b877b3058e0d45af102985a326fdab
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/method-excerpt.md, line 578: "Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain."
// pdd-claim: When the chain is not empty, the new last entry names the hash of the entry that was last before the append.
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn append_names_the_hash_of_the_last_entry(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>, out: Seq<Entry>) -> bool {
    chain.len() > 0 ==> (out.len() > 0 && out[out.len() - 1].prev == hash(chain[chain.len() - 1]))
}

proof fn append_names_the_hash_of_the_last_entry_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, content: Seq<u8>)
    ensures append_names_the_hash_of_the_last_entry(hash, chain, content, spec_append(hash, chain, content)),
{
}

} // verus!
