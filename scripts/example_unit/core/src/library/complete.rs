use vstd::prelude::*;
use crate::library::spec::*;
use crate::statements::*;

verus! {

/// The statements allow exactly the answer of the spec.
pub proof fn statements_determine_spec(member: Member, limit: u32, out: Answer)
    requires
        debt_refuses_every_book(member, limit, out),
        below_the_limit_lends(member, limit, out),
        at_the_limit_refuses(member, limit, out),
    ensures
        out == spec_ask_for_book(member, limit),
{
}

} // verus!
