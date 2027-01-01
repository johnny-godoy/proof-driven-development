// pdd-status: frozen
// pdd-sha256: 8af8e375cdb5176c40fd3946eb967667863a61803db06050b246ec7f71639fc3
// pdd-method-commit: none, because this is an example
// pdd-stale: false
// pdd-source: requirements/library.toml, R1
// pdd-claim: A member who owes money gets no book.
use vstd::prelude::*;
use crate::library::spec::*;

verus! {

pub open spec fn debt_refuses_every_book(member: Member, limit: u32, out: Answer) -> bool {
    member.owes_money ==> out == Answer::RefuseDebt
}

proof fn debt_refuses_every_book_holds(member: Member, limit: u32)
    ensures
        debt_refuses_every_book(member, limit, spec_ask_for_book(member, limit)),
{
}

} // verus!
