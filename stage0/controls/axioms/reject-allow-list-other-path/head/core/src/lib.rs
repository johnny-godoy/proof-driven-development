use vstd::prelude::*;

verus! {

#[verifier::external_body]
pub fn inc(x: u8) -> (r: u8)
    ensures r == x,
{
    x
}

} // verus!
