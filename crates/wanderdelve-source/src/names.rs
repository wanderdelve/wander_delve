//! How packages name things: `<slug>:<id>` is package `<slug>`'s thing `id`, and a bare id is the
//! naming package's own.

/// The package that names `name` with its own, if it does: `stock-sounds` of
/// `stock-sounds:whoosh`, none of a bare name.
pub fn package_of(name: &str) -> Option<&str> {
    name.split_once(':').map(|(slug, _)| slug)
}

/// Name `name`'s id in its package, without the package: `whoosh` of `stock-sounds:whoosh`.
pub fn own_id(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, id)| id)
}

/// Which package's thing `name`, as package `from` names it, is, and its id there: a bare name is
/// `from`'s own.
pub fn split<'a>(from: &'a str, name: &'a str) -> (&'a str, &'a str) {
    name.split_once(':').unwrap_or((from, name))
}

/// Name `name`, as package `from` names it, with its package: a bare name becomes
/// `<from>:<name>`, and one with its package stays as it is.
pub fn qualify(from: &str, name: &str) -> String {
    match name.contains(':') {
        true => name.to_string(),
        false => format!("{from}:{name}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_is_its_packages_own_and_another_says_whose() {
        assert_eq!(package_of("stock-sounds:whoosh"), Some("stock-sounds"));
        assert_eq!(package_of("whoosh"), None);
        assert_eq!(own_id("stock-sounds:whoosh"), "whoosh");
        assert_eq!(own_id("whoosh"), "whoosh");
        assert_eq!(split("mine", "stock-sounds:whoosh"), ("stock-sounds", "whoosh"));
        assert_eq!(split("mine", "whoosh"), ("mine", "whoosh"));
        assert_eq!(qualify("mine", "whoosh"), "mine:whoosh");
        assert_eq!(qualify("mine", "stock-sounds:whoosh"), "stock-sounds:whoosh");
    }
}
