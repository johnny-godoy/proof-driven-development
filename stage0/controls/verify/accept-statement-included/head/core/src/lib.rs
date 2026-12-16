#[path = "../../statements/u/s1.rs"]
mod s1;

use vstd::prelude::*;

verus! {

/// Adds one, and stays at 255. A comment may say assume(x) or admit().
#[verifier::opaque]
pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

pub fn inc(x: u8) -> (r: u8)
    ensures r == spec_inc(x),
{
    let _s = "assume(false)";
    proof { reveal(spec_inc); }
    if x == 255 { 255 } else { x + 1 }
}

} // verus!
