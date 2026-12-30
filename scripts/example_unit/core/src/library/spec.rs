//! Spec of the example unit, from requirements/library.toml.
use vstd::prelude::*;

verus! {

pub struct Member {
    pub books: u32,
    pub owes_money: bool,
}

pub enum Answer {
    Lend,
    RefuseDebt,
    RefuseLimit,
}

/// R1: a debt comes first. R2: then the number of books decides.
pub open spec fn spec_ask_for_book(member: Member, limit: u32) -> Answer {
    if member.owes_money {
        Answer::RefuseDebt
    } else if member.books < limit {
        Answer::Lend
    } else {
        Answer::RefuseLimit
    }
}

// The example of R1.
proof fn golden_debt_without_a_book() {
    assert(spec_ask_for_book(Member { books: 0, owes_money: true }, 3) == Answer::RefuseDebt);
}

// The examples of R2.
proof fn golden_below_the_limit() {
    assert(spec_ask_for_book(Member { books: 2, owes_money: false }, 3) == Answer::Lend);
}

proof fn golden_at_the_limit() {
    assert(spec_ask_for_book(Member { books: 3, owes_money: false }, 3) == Answer::RefuseLimit);
}

} // verus!
