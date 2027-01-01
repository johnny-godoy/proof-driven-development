#[test]
fn a_member_in_debt_hears_about_the_debt() {
    assert_eq!(example_desk::refusal(true), "Please pay first.");
}

#[test]
fn a_member_without_a_debt_hears_about_the_books() {
    assert_eq!(example_desk::refusal(false), "Please bring a book back first.");
}
