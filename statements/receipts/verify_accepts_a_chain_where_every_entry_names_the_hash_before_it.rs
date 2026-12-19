// pdd-status: provisional
// pdd-sha256: e2ccd610c4bcb7ba7f7a576e535fc5a631ed62554842019155ab00ba1f44f621
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0005-excerpt.md: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
// pdd-claim: The check accepts a non-empty chain whose first entry names the start value and whose every later entry names the hash of the entry just before it (depends on the open choice: the start value is the empty sequence).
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
