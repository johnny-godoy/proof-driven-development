use vstd::prelude::*;
use crate::library::spec::*;
use crate::statements::*;

verus! {

pub fn ask_for_book(member: Member, limit: u32) -> (r: Answer)
    ensures
        debt_refuses_every_book(member, limit, r),
        below_the_limit_lends(member, limit, r),
        at_the_limit_refuses(member, limit, r),
{
    if member.owes_money {
        Answer::RefuseDebt
    } else if member.books < limit {
        Answer::Lend
    } else {
        Answer::RefuseLimit
    }
}

} // verus!
