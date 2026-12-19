// pdd-status: frozen
// pdd-sha256: bc3b9e1b8ab39ca9775f7778e968af0bd089dc698b7d0fd989793cb7a6c99924
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: proposals/0005-receipt-hash-chain.md, "What is proved": "the first names the fixed start value"; decisions/0006-receipt-chain.md: "The first entry names an empty value as its previous hash"
// pdd-claim: The check rejects a chain whose first entry names a value other than the start value, the empty sequence (decision 0006).
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, out: bool) -> bool {
    (chain.len() > 0 && chain[0].prev != Seq::<u8>::empty()) ==> !out
}

proof fn verify_rejects_a_first_entry_that_does_not_name_the_start_value_induction(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash, chain, spec_verify(hash, chain)),
    decreases chain.len(),
{
    if chain.len() >= 2 {
        verify_rejects_a_first_entry_that_does_not_name_the_start_value_induction(hash, chain.drop_last());
        assert(chain.drop_last()[0] == chain[0]);
    }
}

proof fn verify_rejects_a_first_entry_that_does_not_name_the_start_value_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_rejects_a_first_entry_that_does_not_name_the_start_value(hash, chain, spec_verify(hash, chain)),
{
    verify_rejects_a_first_entry_that_does_not_name_the_start_value_induction(hash, chain);
}

} // verus!
