use vstd::prelude::*;

verus! {

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

proof fn inc_grows(x: u8)
    requires x < 200,
    ensures spec_inc(x) > x, spec_inc(x) == x + 1,
{
}

proof fn inc_is_not_zero(x: u8)
    ensures spec_inc(x) > 0,
{
}

pub proof fn inc_grows_below_200(x: u8)
    requires x < 200,
    ensures spec_inc(x) > x,
{
    inc_grows(x);
}

} // verus!

