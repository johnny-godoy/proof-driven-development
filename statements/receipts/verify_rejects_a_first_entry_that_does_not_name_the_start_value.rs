// pdd-status: provisional
// pdd-sha256: bd604a4f220541b313658853ba5192d9c2e78f17afe753a8035648362e3160cd
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0005-excerpt.md: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
// pdd-claim: The check rejects a chain whose first entry names a value other than the start value (depends on the open choice: the start value is the empty sequence).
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
