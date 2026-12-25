// pdd-status: red
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0011-full-loop.md: "Five rounds, then ask."; proposals/0014-full-loop-in-the-driver.md, table "The steps of a unit", step 2
// pdd-claim: A unit enters the loop at the spec, without a text and without an approval, and with as many attack rounds as the owner allows.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn new_unit_starts_at_the_spec_with_all_rounds_and_no_approval(limit: u32, out: LoopUnit) -> bool {
    out == LoopUnit { stage: Stage::Spec, text: 0, approved: false, rounds_left: limit }
}

proof fn new_unit_starts_at_the_spec_with_all_rounds_and_no_approval_holds(limit: u32)
    ensures
        new_unit_starts_at_the_spec_with_all_rounds_and_no_approval(limit, spec_new_unit(limit)),
{
}

} // verus!
