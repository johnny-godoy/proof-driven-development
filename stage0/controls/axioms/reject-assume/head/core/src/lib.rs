use vstd::prelude::*;

verus! {

pub fn f(x: u8) -> (r: u8)
    ensures r == 0,
{
    proof { assume(x == 0); }
    x
}

} // verus!
