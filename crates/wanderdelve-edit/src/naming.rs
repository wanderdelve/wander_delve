//! What a package's records can name: its own records by bare id, and those of the packages it's
//! read among as `<package>:<id>`.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value};
use wanderdelve_source::names::{qualify, split};
use wanderdelve_source::{PackageSet, Records};

/// Something a record can name, as the package names it: its own by id, another package's as
/// `<package>:<id>`.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// The packages the records of package `slug` can name things from: its own, then those read among.
pub(crate) fn packages(slug: &str, set: Option<&PackageSet>) -> Vec<String> {
    let members = set.into_iter().flat_map(PackageSet::members);
    std::iter::once(slug.to_string())
        .chain(members.map(|m| m.slug().to_string()).filter(|s| s != slug))
        .collect()
}

/// A package's own records, and those of the packages it's read among, read as they're asked for.
pub(crate) struct Among<'a> {
    pub slug: &'a str,
    pub own: &'a Records,
    pub set: Option<&'a PackageSet>,
    pub others: &'a mut BTreeMap<String, Records>,
}

impl<'a> Among<'a> {
    /// Package `from`'s records: its own, or one's it's read among; None for one it isn't.
    pub fn records(self, from: &str) -> Result<Option<&'a Records>, String> {
        if from == self.slug {
            return Ok(Some(self.own));
        }
        let Some(member) = self.set.and_then(|s| s.get(from)) else {
            return Ok(None);
        };
        if !self.others.contains_key(from) {
            let records = Records::read(&member.folder, "records").map_err(|e| format!("{from}: {e}"))?;
            self.others.insert(from.to_string(), records);
        }
        Ok(self.others.get(from))
    }

    /// The same package, for asking something else of it.
    fn again(&mut self) -> Among<'_> {
        Among {
            slug: self.slug,
            own: self.own,
            set: self.set,
            others: self.others,
        }
    }

    /// The record of `kind` that `id` names.
    pub fn named(self, kind: &str, id: &str) -> Option<&'a Map<String, Value>> {
        let (from, own) = split(self.slug, id);
        let (from, own) = (from.to_string(), own.to_string());
        self.records(&from).ok()??.get(kind, &own)
    }

    /// Gives `each` every record of `kind` that can be named, with the id that names it. A package
    /// whose records can't be read is left out.
    pub fn each(mut self, kind: &str, mut each: impl FnMut(String, &Map<String, Value>)) {
        for from in packages(self.slug, self.set) {
            let own = from == self.slug;
            let Ok(Some(records)) = self.again().records(&from) else {
                continue;
            };
            for (id, r) in records.of(kind) {
                each(if own { id.to_string() } else { qualify(&from, id) }, r);
            }
        }
    }

    /// Every record of `kind` that can be named, by name then id.
    pub fn nameable(self, kind: &str) -> Vec<Named> {
        let mut out = Vec::new();
        self.each(kind, |id, r| {
            let name = r.get("name").and_then(Value::as_str).unwrap_or(&id).to_string();
            out.push(Named { id, name });
        });
        out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        out
    }
}
