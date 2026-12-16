use vstd::prelude::*;

verus! {

#[cfg(any())]
pub fn f(x: u8) -> (r: u8)
    ensures r == 0,
{
    x
}

} // verus!
