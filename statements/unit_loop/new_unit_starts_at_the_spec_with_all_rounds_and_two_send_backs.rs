// pdd-status: frozen
// pdd-sha256: 8bfdf6299bd978565856c63d5e2fd6db46ffd33c22438d048543174e128560cf
// pdd-method-commit: f0cddff61fa0960351b840cf38e5a6e3c682df2e
// pdd-stale: false
// pdd-source: decisions/0011-full-loop.md: "Five rounds, then ask."; decisions/0013-next-step-of-a-unit.md: "An agent may send it back, but at most twice, and then it asks me."
// pdd-claim: A unit enters the loop at the spec, without a text and without an approval, with as many attack rounds as the owner allows, and with two times that an agent may send it back.
use vstd::prelude::*;

verus! {

use crate::unit_loop::spec::*;

pub open spec fn new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs(limit: u32, out: LoopUnit) -> bool {
    out == LoopUnit { stage: Stage::Spec, text: 0, approved: false, rounds_left: limit, send_backs_left: 2 }
}

proof fn new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs_holds(limit: u32)
    ensures
        new_unit_starts_at_the_spec_with_all_rounds_and_two_send_backs(limit, spec_new_unit(limit)),
{
}

} // verus!
