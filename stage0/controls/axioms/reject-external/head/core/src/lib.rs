use vstd::prelude::*;

verus! {

#[verifier::external]
pub fn g(x: u8) -> u8 { x }

} // verus!
