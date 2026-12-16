use vstd::prelude::*;

verus! {

pub struct Counter {
    pub n: u8,
}

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

pub fn inc(x: u8) -> (r: u8)
    requires x < 200,
    ensures r == spec_inc(x), r > x,
{
    x + 1
}

pub fn twice(x: u8) -> (r: u8)
    requires x < 100,
    ensures r == 2 * x,
{
    x * 2
}

} // verus!
