// pdd-status: frozen
// pdd-sha256: 4073a5a6d6928b14d0e9c2bfef00929e655b8ff82bb0042ef0cf148cc71a822b
// pdd-method-commit: none, because this is an example
// pdd-stale: false
// pdd-source: requirements/library.toml, R2
// pdd-claim: A member without a debt gets no book when they have as many books as the limit, or more.
use vstd::prelude::*;
use crate::library::spec::*;

verus! {

pub open spec fn at_the_limit_refuses(member: Member, limit: u32, out: Answer) -> bool {
    !member.owes_money && member.books >= limit ==> out == Answer::RefuseLimit
}

proof fn at_the_limit_refuses_holds(member: Member, limit: u32)
    ensures
        at_the_limit_refuses(member, limit, spec_ask_for_book(member, limit)),
{
}

} // verus!
