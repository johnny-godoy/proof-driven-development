// pdd-status: frozen
// pdd-sha256: 26de8839207150a70a50a1a534130f16fc25c9c34a1c604718c88eada7f11d99
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: docs/method.md, "Receipts and reproducibility": "Append each receipt to `events.jsonl` with the hash of the previous entry, so a rewrite of history breaks the chain."; proposals/0005-receipt-hash-chain.md, "What is proved": "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"; decisions/0006-receipt-chain.md: "The first entry names an empty value as its previous hash"
// pdd-claim: The check accepts a non-empty chain whose first entry names the start value, the empty sequence (decision 0006), and whose every later entry names the hash of the entry just before it.
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, out: bool) -> bool
    decreases chain.len(),
{
    if out || chain.len() == 0 {
        true
    } else if chain.len() == 1 {
        chain[0].prev != Seq::<u8>::empty()
    } else {
        chain[chain.len() - 1].prev != hash(chain[chain.len() - 2])
            || verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain.drop_last(), false)
    }
}

proof fn verify_accepts_a_chain_where_every_entry_names_the_hash_before_it_induction(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain, spec_verify(hash, chain)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        verify_accepts_a_chain_where_every_entry_names_the_hash_before_it_induction(hash, chain.drop_last());
    }
}

proof fn verify_accepts_a_chain_where_every_entry_names_the_hash_before_it_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_accepts_a_chain_where_every_entry_names_the_hash_before_it(hash, chain, spec_verify(hash, chain)),
{
    verify_accepts_a_chain_where_every_entry_names_the_hash_before_it_induction(hash, chain);
}

} // verus!
