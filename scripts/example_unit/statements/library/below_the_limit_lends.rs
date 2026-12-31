// pdd-status: frozen
// pdd-sha256: c11057d342a92e105a5a3efff95c7c176ef7ff5e8844b799813b1254a18025f5
// pdd-method-commit: none, because this is an example
// pdd-stale: false
// pdd-source: requirements/library.toml, R2
// pdd-claim: A member without a debt gets a book when they have fewer books than the limit.
use vstd::prelude::*;
use crate::library::spec::*;

verus! {

pub open spec fn below_the_limit_lends(member: Member, limit: u32, out: Answer) -> bool {
    !member.owes_money && member.books < limit ==> out == Answer::Lend
}

proof fn below_the_limit_lends_holds(member: Member, limit: u32)
    ensures
        below_the_limit_lends(member, limit, spec_ask_for_book(member, limit)),
{
}

} // verus!
