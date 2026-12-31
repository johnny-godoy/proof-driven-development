use vstd::prelude::*;

verus! {

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

pub proof fn inc_grows_below_200(x: u8)
    requires x < 200,
    ensures spec_inc(x) > x, spec_inc(x) == x + 1,
{
}

} // verus!

