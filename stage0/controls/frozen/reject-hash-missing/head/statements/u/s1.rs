// pdd-statement: u/S1
// pdd-status: frozen
// pdd-method-commit: 1111111111111111111111111111111111111111
// pdd-stale: false
// pdd-source: docs/method.md, section The loop
use vstd::prelude::*;

verus! {

pub open spec fn s1(x: u8, r: u8) -> bool { r >= x }

} // verus!
