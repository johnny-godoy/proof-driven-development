use vstd::prelude::*;

verus! {

#[verifier::rlimit(infinity)]
pub fn f(x: u8) -> (r: u8)
    ensures r == x,
{
    x
}

} // verus!
