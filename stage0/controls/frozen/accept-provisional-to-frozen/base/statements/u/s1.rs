// pdd-statement: u/S1
// pdd-status: provisional
// pdd-method-commit: 1111111111111111111111111111111111111111
// pdd-stale: false
// pdd-sha256: 7c10194e61382e6f0913746c58146c9f645f77cae6c6e027ad5142eb230f0ae6
// pdd-source: docs/method.md, section The loop
use vstd::prelude::*;

verus! {

pub open spec fn s1(x: u8, r: u8) -> bool { r >= x }

} // verus!
