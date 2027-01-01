use vstd::prelude::*;

verus! {

pub fn f(x: u16) -> u8 {
    #[verifier::truncate] (x as u8)
}

} // verus!
