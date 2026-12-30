use vstd::prelude::*;

verus! {

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

spec fn limit() -> u8 { 200 }

pub open spec fn below_limit(x: u8) -> bool { x < limit() }

} // verus!

