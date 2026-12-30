//! The desk of the library: normal code around the unit. A claim can rest on its tests.

/// What the desk says when a member may not take a book.
pub fn refusal(owes_money: bool) -> &'static str {
    if owes_money { "Please pay first." } else { "Please bring a book back first." }
}
