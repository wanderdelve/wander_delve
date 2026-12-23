//! Icons: the small pictures items, item templates, professions, abilities and statuses show, each a white shape on a
//! clear ground in an SVG file. An icon is an asset of kind `icons` in any package, `<name>.json`
//! naming `<name>.svg` and its author.
//!
//! Icon names aren't each package's own, as other names are. `<slug>:<name>` is package `<slug>`'s
//! icon, but a bare name is the World's own icon of that name if it has one, or else the first other
//! package's, in order of slug. So a World can draw any icon its packages name in its own way.

use std::collections::BTreeMap;

use crate::assets::Listed;
use crate::{Error, PackageSet};

/// The asset kind icons are.
pub const KIND: &str = "icons";

/// Every icon of a set of packages, as World `world` finds them by name.
pub struct Icons {
    world: String,
    /// Each package's icons by name, in order of slug.
    packages: Vec<(String, BTreeMap<String, Listed>)>,
}

/// An icon found: the package it's in, and its asset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found<'a> {
    pub slug: &'a str,
    pub listed: &'a Listed,
}

impl Icons {
    /// The icons of `set`'s packages, as World `world` finds them, their files unread.
    pub fn of(set: &PackageSet, world: &str) -> Result<Icons, Error> {
        let mut packages: Vec<(String, BTreeMap<String, Listed>)> = Vec::new();
        for (member, listed) in set.list(KIND)? {
            let slug = member.slug();
            if packages.last().is_none_or(|(s, _)| s != slug) {
                packages.push((slug.to_string(), BTreeMap::new()));
            }
            let (_, icons) = packages.last_mut().expect("just pushed");
            icons.insert(listed.id.clone(), listed);
        }
        Ok(Icons {
            world: world.to_string(),
            packages,
        })
    }

    /// The icon `name` names, or None where no package has it.
    pub fn find(&self, name: &str) -> Option<Found<'_>> {
        fn found<'a>((slug, icons): &'a (String, BTreeMap<String, Listed>), id: &str) -> Option<Found<'a>> {
            icons.get(id).map(|listed| Found { slug, listed })
        }
        if let Some(slug) = crate::names::package_of(name) {
            let id = crate::names::own_id(name);
            return self
                .packages
                .iter()
                .find(|(s, _)| s == slug)
                .and_then(|p| found(p, id));
        }
        let world = self.packages.iter().filter(|(s, _)| *s == self.world);
        let others = self.packages.iter().filter(|(s, _)| *s != self.world);
        world.chain(others).find_map(|p| found(p, name))
    }

    /// Icon `name`'s SVG, from its package in `set`, or None where no package has it.
    pub fn read(&self, set: &PackageSet, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(found) = self.find(name) else {
            return Ok(None);
        };
        match set.get(found.slug) {
            Some(member) => member.folder.read(&found.listed.path),
            None => Ok(None),
        }
    }
}

/// The kinds of record whose own `icon` names an icon.
const WITH_ICONS: [&str; 5] = ["items", "item-templates", "professions", "abilities", "statuses"];

/// The kinds of record holding abilities and statuses that name icons.
const HOLDING_ICONS: [&str; 2] = ["classes", "kits"];

/// The icons a record of `kind` names, each with what names it: "" for the record itself, or
/// `ability <id>` or `status <id>` for one it holds.
pub fn named_by(kind: &str, record: &serde_json::Value) -> Vec<(String, String)> {
    fn icon(v: &serde_json::Value) -> Option<&str> {
        v.get("icon")
            .and_then(serde_json::Value::as_str)
            .filter(|i| !i.is_empty())
    }
    let mut out = Vec::new();
    if WITH_ICONS.contains(&kind)
        && let Some(i) = icon(record)
    {
        out.push((String::new(), i.to_string()));
    }
    if HOLDING_ICONS.contains(&kind) {
        for (list, what) in [("abilities", "ability"), ("statuses", "status")] {
            let parts = record.get(list).and_then(serde_json::Value::as_array);
            for part in parts.into_iter().flatten() {
                if let Some(i) = icon(part) {
                    let id = part
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default();
                    out.push((format!("{what} {id}"), i.to_string()));
                }
            }
        }
    }
    out
}

impl Icons {
    /// What of a record of `kind` names an icon this set hasn't got, as sentences.
    pub fn missing(&self, kind: &str, record: &serde_json::Value) -> Vec<String> {
        named_by(kind, record)
            .into_iter()
            .filter(|(_, icon)| self.find(icon).is_none())
            .map(|(what, icon)| match what.as_str() {
                "" => format!("icon {icon} isn't in any package here"),
                _ => format!("{what}'s icon {icon} isn't in any package here"),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Asset;
    use crate::{Manifest, Package};
    use std::path::{Path, PathBuf};

    /// Writes package `slug` in `root`, with an icon of each name in `icons` whose SVG says which
    /// package it's from.
    fn package(root: &Path, slug: &str, icons: &[&str]) -> PathBuf {
        let mut package = Package::new(Manifest::new(slug, slug));
        for name in icons {
            let serde_json::Value::Object(meta) = serde_json::json!({"author": "Someone"}) else {
                unreachable!()
            };
            let svg = format!("<svg>{slug}</svg>").into_bytes();
            let asset = Asset::new(meta, &format!("{name}.svg"), svg);
            package.assets.insert(KIND, name, asset).unwrap();
        }
        let path = root.join(slug);
        package.write(&path).unwrap();
        path
    }

    fn set(root: &Path) -> PackageSet {
        PackageSet::open(&[
            package(root, "world", &["boots", "own"]),
            package(root, "stock-a", &["boots", "sword", "shield"]),
            package(root, "stock-b", &["sword", "bag"]),
        ])
        .unwrap()
    }

    fn from(icons: &Icons, name: &str) -> Option<String> {
        icons.find(name).map(|f| format!("{}:{}", f.slug, f.listed.id))
    }

    #[test]
    fn a_bare_name_is_the_worlds_own_icon_first_then_the_first_package_by_slug() {
        let dir = tempfile::tempdir().unwrap();
        let icons = Icons::of(&set(dir.path()), "world").unwrap();
        assert_eq!(from(&icons, "boots").as_deref(), Some("world:boots"));
        assert_eq!(from(&icons, "sword").as_deref(), Some("stock-a:sword"));
        assert_eq!(from(&icons, "bag").as_deref(), Some("stock-b:bag"));
        assert_eq!(from(&icons, "nope"), None);
    }

    #[test]
    fn a_name_with_its_package_is_that_packages_icon_alone() {
        let dir = tempfile::tempdir().unwrap();
        let icons = Icons::of(&set(dir.path()), "world").unwrap();
        assert_eq!(from(&icons, "stock-a:boots").as_deref(), Some("stock-a:boots"));
        assert_eq!(from(&icons, "stock-b:sword").as_deref(), Some("stock-b:sword"));
        assert_eq!(from(&icons, "stock-b:boots"), None);
        assert_eq!(from(&icons, "stock-gone:boots"), None);
    }

    #[test]
    fn reads_the_svg_of_the_icon_found() {
        let dir = tempfile::tempdir().unwrap();
        let set = set(dir.path());
        let icons = Icons::of(&set, "world").unwrap();
        assert_eq!(
            icons.read(&set, "boots").unwrap(),
            Some(b"<svg>world</svg>".to_vec())
        );
        assert_eq!(
            icons.read(&set, "sword").unwrap(),
            Some(b"<svg>stock-a</svg>".to_vec())
        );
        assert_eq!(icons.read(&set, "nope").unwrap(), None);
    }
}
