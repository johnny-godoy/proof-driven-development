// pdd-status: frozen
// pdd-sha256: 992c2d62cc01eb20d48d6929ee4150d32b2e78c32c009d9fd459ace2124d6a57
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Receipts and reproducibility": "Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain."
// pdd-claim: When the check accepts a chain, every entry after the first names the hash of the entry just before it.
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, out: bool) -> bool
    decreases chain.len(),
{
    if !out || chain.len() < 2 {
        true
    } else {
        chain[chain.len() - 1].prev == hash(chain[chain.len() - 2])
            && verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain.drop_last(), true)
    }
}

proof fn verify_rejects_an_entry_that_does_not_name_the_hash_before_it_induction(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain, spec_verify(hash, chain)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        verify_rejects_an_entry_that_does_not_name_the_hash_before_it_induction(hash, chain.drop_last());
    }
}

proof fn verify_rejects_an_entry_that_does_not_name_the_hash_before_it_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_rejects_an_entry_that_does_not_name_the_hash_before_it(hash, chain, spec_verify(hash, chain)),
{
    verify_rejects_an_entry_that_does_not_name_the_hash_before_it_induction(hash, chain);
}

} // verus!
