//! Names for an origin's people, from `names/<id>.json` records (`schema/names.schema.json`):
//! given names by which way a look leans, and family names. Every record for an origin adds to its
//! lists, and a World's change to another package's record replaces what it changes. An origin
//! with no record gets the game's own names.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::source::Source;

/// Which way a look leans, for picking a given name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lean {
    Feminine,
    Masculine,
    /// Neither way, which takes any given name.
    Neither,
}

/// One origin's names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NameList {
    pub feminine: Vec<String>,
    pub masculine: Vec<String>,
    pub either: Vec<String>,
    pub family: Vec<String>,
}

impl NameList {
    /// The given names for a look leaning `lean`: its way's and either's, every given name for a
    /// look leaning neither way, and every given name where its way has none.
    pub fn given(&self, lean: Lean) -> Vec<&str> {
        let way: &[String] = match lean {
            Lean::Feminine => &self.feminine,
            Lean::Masculine => &self.masculine,
            Lean::Neither => &[],
        };
        let mut out: Vec<&str> = way.iter().chain(&self.either).map(String::as_str).collect();
        if out.is_empty() || lean == Lean::Neither {
            out = self
                .feminine
                .iter()
                .chain(&self.masculine)
                .chain(&self.either)
                .map(String::as_str)
                .collect();
        }
        out
    }

    /// Adds `other`'s names that it hasn't already.
    fn add(&mut self, other: NameList) {
        for (mine, theirs) in [
            (&mut self.feminine, other.feminine),
            (&mut self.masculine, other.masculine),
            (&mut self.either, other.either),
            (&mut self.family, other.family),
        ] {
            for name in theirs {
                if !name.is_empty() && !mine.contains(&name) {
                    mine.push(name);
                }
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.feminine.is_empty() && self.masculine.is_empty() && self.either.is_empty()
    }
}

#[derive(Deserialize)]
struct Record {
    #[serde(default)]
    origin: String,
    #[serde(flatten)]
    names: NameList,
}

/// Every origin's names, by origin id as the World names it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names(BTreeMap<String, NameList>);

impl Names {
    /// Origin `origin`'s names, or the game's own where it has no given names.
    pub fn of(&self, origin: &str) -> &NameList {
        match self.0.get(origin) {
            Some(list) if !list.is_empty() => list,
            _ => &GAME_NAMES,
        }
    }
}

/// The names an origin gets with none of its own.
static GAME_NAMES: std::sync::LazyLock<NameList> = std::sync::LazyLock::new(|| {
    let list = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    NameList {
        feminine: list(&[
            "Alda", "Brenna", "Cora", "Della", "Elsa", "Fenna", "Greta", "Hilde", "Isla", "Mira", "Nell",
            "Wren",
        ]),
        masculine: list(&[
            "Aldric", "Bram", "Corin", "Dunstan", "Edric", "Finn", "Garth", "Hal", "Ivo", "Merek", "Osric",
            "Tam",
        ]),
        either: list(&["Ash", "Jory", "Kit", "Rowan", "Robin", "Sage"]),
        family: list(&[
            "Ashford",
            "Brook",
            "Carter",
            "Dale",
            "Fairweather",
            "Fletcher",
            "Hale",
            "Marsh",
            "Thatcher",
            "Underhill",
            "Westwood",
            "Wright",
        ]),
    }
});

/// Every origin's names, from the World's own `names` records and the other packages', with the
/// World's changes to those laid over them.
pub(crate) fn read_names(source: &Source) -> Names {
    let mut out: BTreeMap<String, NameList> = BTreeMap::new();
    let records = source
        .own_records("names")
        .into_iter()
        .chain(source.others_changed_seen("names"));
    for (id, v) in records {
        match serde_json::from_value::<Record>(v) {
            Ok(r) if !r.origin.is_empty() => out.entry(r.origin).or_default().add(r.names),
            Ok(_) => tracing::warn!("worlds: skipping names {id}: it names no origin"),
            Err(e) => tracing::warn!("worlds: skipping names {id}: {e}"),
        }
    }
    Names(out)
}
