//! What a placed object's loot can name, as the old browser editor offered it: the loot tables
//! and items the Land's package and the packages read among have, as the package names them, its
//! own by id and another's as `<package>:<id>`; and what loot names that isn't there. A package
//! that wasn't read can't be checked, so what it names passes.

use serde::Serialize;
use serde_json::{Map, Value};

use crate::Editing;

/// A loot table or an item that loot can name.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Named {
    /// As loot names it.
    pub id: String,
    pub name: String,
}

/// How many item suggestions `items_like` gives at most.
pub const MOST_SUGGESTIONS: usize = 50;

impl Editing {
    /// The packages loot can name things from: the Land's own, then those read among.
    fn loot_packages(&self) -> Vec<String> {
        let slug = self.slug().to_string();
        let mut out = vec![slug.clone()];
        if let Some(set) = self.surface.as_ref().and_then(|s| s.set.as_ref()) {
            out.extend(
                set.members()
                    .iter()
                    .map(|m| m.slug().to_string())
                    .filter(|s| *s != slug),
            );
        }
        out
    }

    /// Every record of `kind` loot can name, by name then id.
    fn nameable(&mut self, kind: &str) -> Vec<Named> {
        let slug = self.slug().to_string();
        let mut out = Vec::new();
        for from in self.loot_packages() {
            let Ok(Some(records)) = self.package_records(&from) else {
                continue;
            };
            for (id, r) in records.of(kind) {
                let id = if from == slug {
                    id.to_string()
                } else {
                    wanderdelve_source::names::qualify(&from, id)
                };
                let name = r.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
                out.push(Named { id, name });
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// The loot tables loot can name.
    pub fn loot_tables(&mut self) -> Vec<Named> {
        self.nameable("loot-tables")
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
        let mut found: Vec<Named> = self.nameable("items").into_iter().filter(has).collect();
        found.sort_by_key(|n| !starts(n));
        found.truncate(MOST_SUGGESTIONS);
        found
    }

    /// Whether `reference` names a record of `kind` there is: the Land's package's own by id, or
    /// for an item a bare id any of its collections has; another's `<package>:<id>`, which passes
    /// when that package wasn't read.
    fn names_one(&mut self, kind: &str, reference: &str) -> bool {
        let slug = self.slug().to_string();
        let (from, own) = wanderdelve_source::names::split(&slug, reference);
        let (from, own) = (from.to_string(), own.to_string());
        if from != slug && !self.loot_packages().contains(&from) {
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
