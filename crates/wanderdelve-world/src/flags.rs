//! Character flags: what the game remembers of each character, such as that the mayor's cellar was
//! opened for it. A flag is a record of a package, and a character has it or hasn't.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::source::Source;

/// A flag a character can have.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Flag {
    pub id: String,
    /// What authors and admins see it called.
    pub name: String,
}

/// Whether `id` can be a flag's: lowercase letters, digits, `-` and `_`, after `<slug>:` for
/// another package's.
pub fn is_flag_id(id: &str) -> bool {
    let id = wanderdelve_source::names::own_id(id);
    (1..=64).contains(&id.len())
        && !id.starts_with(['-', '_'])
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase() || b == b'-' || b == b'_')
}

/// The world's flags by id, its own and other packages' (`<slug>:<id>`), leaving out what it can't
/// read.
pub(crate) fn read_flags(source: &Source) -> BTreeMap<String, Flag> {
    let mut out = BTreeMap::new();
    for (id, raw) in source.all_records("flags") {
        match serde_json::from_value::<Flag>(raw) {
            Ok(f) if is_flag_id(&f.id) && !f.name.is_empty() => {
                out.insert(f.id.clone(), f);
            }
            Ok(_) => tracing::warn!("worlds: skipping flag {id:?}: it needs an id and a name"),
            Err(e) => tracing::warn!("worlds: skipping flag {id:?}: {e}"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_id_is_plain_after_its_package() {
        assert!(is_flag_id("mayors-cellar") && is_flag_id("fragment:mayors-cellar"));
        for bad in ["", "Cellar", "-cellar", "a b", "fragment:", &"a".repeat(65)] {
            assert!(!is_flag_id(bad), "{bad:?}");
        }
    }
}
