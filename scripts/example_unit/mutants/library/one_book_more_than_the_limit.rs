// pdd-mutant: library/one_book_more_than_the_limit
// pdd-input: (Member { books: 3, owes_money: false }, 3)
// pdd-idea: the limit counts as allowed
// pdd-why-wrong: R2: "a member with 3 books gets none" at the limit 3
pub open spec fn mutant_ask_for_book(member: Member, limit: u32) -> Answer {
    if member.owes_money {
        Answer::RefuseDebt
    } else if member.books <= limit {
        Answer::Lend
    } else {
        Answer::RefuseLimit
    }
}
