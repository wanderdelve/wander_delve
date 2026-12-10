//! What a record says of who last wrote it: `"$written": {"build": ..., "at": ...}`, the last
//! field of its JSON in a package's source, and a column beside it in a release. The program
//! writing sets its build as it starts (`set_build`); one that doesn't writes `unknown`.

use std::sync::OnceLock;

static BUILD: OnceLock<String> = OnceLock::new();

/// Sets the build this program stamps what it writes with, such as `0.1.0+abc1234`. Only the
/// first call counts.
pub fn set_build(build: &str) {
    let _ = BUILD.set(build.to_string());
}

/// The build this program stamps what it writes with.
pub fn build() -> &'static str {
    BUILD.get().map_or("unknown", String::as_str)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_build_is_set_once() {
        super::set_build("0.1.0+abc1234");
        super::set_build("0.2.0+later");
        assert_eq!(super::build(), "0.1.0+abc1234");
    }
}
