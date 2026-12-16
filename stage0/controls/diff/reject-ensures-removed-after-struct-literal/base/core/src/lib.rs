use vstd::prelude::*;

verus! {

pub struct Counter {
    pub n: u8,
}

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

pub fn inc(x: u8) -> (r: u8)
    requires x < 200,
    ensures Counter { n: r } == Counter { n: spec_inc(x) }, r > x,
{
    x + 1
}

} // verus!
