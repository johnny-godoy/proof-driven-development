use vstd::prelude::*;

verus! {

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

pub fn inc(x: u8) -> (r: u8)
    ensures r == spec_inc(x),
{
    if x == 255 { 255u8 } else { x + 1 }
}

} // verus!
