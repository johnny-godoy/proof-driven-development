// pdd-statement: u/S1
// pdd-status: draft
// pdd-method-commit: 1111111111111111111111111111111111111111
// pdd-stale: false
// pdd-source: docs/method.md, section The loop
use vstd::prelude::*;

verus! {

pub proof fn l()
    ensures false,
{
    admit();
}

} // verus!
