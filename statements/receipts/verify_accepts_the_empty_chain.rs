// pdd-status: frozen
// pdd-sha256: 423e93daba95be4f5cc998636a15f42c2da05cb5d3506c9abdebb7b61ff2bf3d
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0006-receipt-chain.md: "An empty log passes the check"
// pdd-claim: The check accepts the empty chain, which has no entry that names a wrong hash (decision 0006).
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
