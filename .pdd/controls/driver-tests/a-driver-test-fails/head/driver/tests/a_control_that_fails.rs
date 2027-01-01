//! The negative control of the gate `driver-tests`. Cargo runs the test files in the order of their names.

#[test]
fn this_test_always_fails() {
    panic!("the negative control of driver-tests");
}
