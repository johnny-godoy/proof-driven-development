use vstd::prelude::*;

#[path = "../../statements/library/at_the_limit_refuses.rs"]
pub mod at_the_limit_refuses;
pub use at_the_limit_refuses::*;

#[path = "../../statements/library/below_the_limit_lends.rs"]
pub mod below_the_limit_lends;
pub use below_the_limit_lends::*;

#[path = "../../statements/library/debt_refuses_every_book.rs"]
pub mod debt_refuses_every_book;
pub use debt_refuses_every_book::*;

verus! {
} // verus!
