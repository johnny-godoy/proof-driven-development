// pdd-status: provisional
// pdd-sha256: 4d3a6b171dc52d6272141db3f6436d1eab23ddb8292730a64a728b6c07a0a8d0
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: source/proposal-0005-excerpt.md: "The check accepts a chain exactly when every entry names the hash of the entry before it, and the first names the fixed start value"
// pdd-claim: The check accepts the empty chain, which has no entry that names a wrong hash (depends on the open choice: the empty chain verifies).
use vstd::prelude::*;
use crate::receipts::spec::*;

verus! {

pub open spec fn verify_accepts_the_empty_chain(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>, out: bool) -> bool {
    chain.len() == 0 ==> out
}

proof fn verify_accepts_the_empty_chain_holds(hash: spec_fn(Entry) -> Hash, chain: Seq<Entry>)
    ensures verify_accepts_the_empty_chain(hash, chain, spec_verify(hash, chain)),
{
}

} // verus!
