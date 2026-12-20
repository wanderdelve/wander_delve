//! What a placed object's loot can name, as the old browser editor offered it: the loot tables
//! and items the Land's package and the packages read among have, as the package names them, its
//! own by id and another's as `<package>:<id>`; and what loot names that isn't there. A package
//! that wasn't read can't be checked, so what it names passes.

use serde_json::{Map, Value};

use crate::Editing;
use crate::naming::{Named, packages};

/// How many item suggestions `items_like` gives at most.
pub const MOST_SUGGESTIONS: usize = 50;

impl Editing {
    /// The loot tables loot can name.
    pub fn loot_tables(&mut self) -> Vec<Named> {
        self.among().nameable("loot-tables")
    }

    /// The character flags a placed object can go by.
    pub fn flags(&mut self) -> Vec<Named> {
        self.among().nameable("flags")
    }

    /// Up to MOST_SUGGESTIONS items whose id or name has `text` in it, any case: those whose id
    /// or name starts with it first.
    pub fn items_like(&mut self, text: &str) -> Vec<Named> {
        let t = text.trim().to_lowercase();
        let has = |n: &Named| n.id.to_lowercase().contains(&t) || n.name.to_lowercase().contains(&t);
        let starts = |n: &Named| {
            let own = n.id.rsplit([':', '/']).next().unwrap_or(&n.id).to_lowercase();
            own.starts_with(&t) || n.name.to_lowercase().starts_with(&t)
        };
        let mut found: Vec<Named> = self.among().nameable("items").into_iter().filter(has).collect();
        found.sort_by_key(|n| !starts(n));
        found.truncate(MOST_SUGGESTIONS);
        found
    }

    /// Whether `reference` names a record of `kind` there is: the Land's package's own by id, or
    /// for an item a bare id any of its collections has; another's `<package>:<id>`, which passes
    /// when that package wasn't read.
    pub(crate) fn names_one(&mut self, kind: &str, reference: &str) -> bool {
        let slug = self.slug().to_string();
        let (from, own) = wanderdelve_source::names::split(&slug, reference);
        let (from, own) = (from.to_string(), own.to_string());
        if from != slug && !packages(&slug, self.among().set).contains(&from) {
            return true;
        }
        let Ok(Some(records)) = self.package_records(&from) else {
            return true;
        };
        if records.get(kind, &own).is_some() {
            return true;
        }
        kind == "items"
            && !own.contains('/')
            && records
                .of(kind)
                .any(|(id, _)| id.rsplit_once('/').is_some_and(|(_, bare)| bare == own))
    }

    /// What loot `loot` names that isn't there: its table, the items of a table of its own, and
    /// its items. None when all is.
    pub fn loot_problem(&mut self, loot: &Map<String, Value>) -> Option<String> {
        match loot.get("table") {
            Some(Value::String(t)) if !self.names_one("loot-tables", t) => {
                return Some(format!("there's no loot table {t}"));
            }
            Some(Value::Object(own)) => {
                let items: Vec<String> = own
                    .get("bands")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|b| b.get("pools")?.as_array())
                    .flatten()
                    .filter_map(|p| p.get("items")?.as_array())
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect();
                if let Some(i) = items.iter().find(|i| !self.names_one("items", i)) {
                    return Some(format!("its loot table names {i}, an item there isn't"));
                }
            }
            _ => {}
        }
        let items: Vec<String> = loot
            .get("items")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|e| e.get("item")?.as_str())
            .map(String::from)
            .collect();
        items
            .iter()
            .find(|i| !self.names_one("items", i))
            .map(|i| format!("its loot names {i}, an item there isn't"))
    }
}
