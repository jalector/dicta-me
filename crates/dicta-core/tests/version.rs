use dicta_core::VERSION;

#[test]
fn rnf06_exposes_core_version() {
    assert_eq!(VERSION, "0.1.0");
}
