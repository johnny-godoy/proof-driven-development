use vstd::prelude::*;

verus! {

pub struct Counter {
    pub n: u8,
}

pub open spec fn spec_inc(x: u8) -> u8 { if x == 255 { 255 } else { (x + 1) as u8 } }

} // verus!
