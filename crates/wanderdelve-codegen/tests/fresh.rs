//! The generated modules match the schemas they come from.

#[test]
fn generated_modules_are_current() {
    for target in wanderdelve_codegen::TARGETS {
        let want = target.generate().unwrap();
        let have = std::fs::read_to_string(target.output_path()).unwrap_or_default();
        assert!(
            have == want,
            "{} is out of date with schema/{}: run `cargo run -p wanderdelve-codegen`",
            target.output,
            target.schema
        );
    }
}
