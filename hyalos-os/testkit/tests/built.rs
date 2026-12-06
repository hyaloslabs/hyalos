//! Cargo builds a package's programs only for its own integration tests, so this test makes
//! `cargo test --workspace` build `standin` beside the other crates' tests that start it
//! (ADR-0153).

#[test]
fn testkit_the_stand_in_is_built() {
    assert!(std::path::Path::new(env!("CARGO_BIN_EXE_standin")).is_file());
}
