//! How Build's list groups packages: by what each holds, and what each World uses.

use std::collections::BTreeSet;

use wanderdelve_source::manifest::{Holds, Manifest, WORLD};

/// What a package is mostly for, in the order the list shows them. A package is in the first that
/// fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Group {
    Worlds,
    Lands,
    Rules,
    Creatures,
    Looks,
    Empty,
    Unread,
}

/// The kinds of records that make rules, and those that fill a Land.
const RULES: [&str; 6] = [
    "classes",
    "origins",
    "professions",
    "abilities",
    "statuses",
    "flags",
];
const CREATURES: [&str; 6] = [
    "creatures",
    "npcs",
    "kits",
    "items",
    "item-templates",
    "loot-tables",
];

impl Group {
    /// The group of a package holding `holds`, or of one that couldn't be read.
    pub fn of(holds: Option<&Holds>) -> Group {
        let Some(holds) = holds else {
            return Group::Unread;
        };
        let any = |kinds: &[&str]| holds.records.iter().any(|k| kinds.contains(&k.as_str()));
        if any(&[WORLD]) {
            Group::Worlds
        } else if !holds.lands.is_empty() {
            Group::Lands
        } else if any(&RULES) {
            Group::Rules
        } else if any(&CREATURES) {
            Group::Creatures
        } else if !holds.records.is_empty() || !holds.assets.is_empty() {
            Group::Looks
        } else {
            Group::Empty
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Group::Worlds => "Worlds",
            Group::Lands => "Lands",
            Group::Rules => "Classes and rules",
            Group::Creatures => "Creatures and items",
            Group::Looks => "Buildings, art and sound",
            Group::Empty => "Empty so far",
            Group::Unread => "Can't be opened",
        }
    }
}

/// `items` by group, the groups in order and each one's items in the order they came.
pub(super) fn grouped<T>(items: &[T], of: impl Fn(&T) -> Group) -> Vec<(Group, Vec<&T>)> {
    let groups: BTreeSet<Group> = items.iter().map(&of).collect();
    let within = |g| items.iter().filter(|i| of(i) == g).collect();
    groups.into_iter().map(|g| (g, within(g))).collect()
}

/// The slugs of the packages the one `manifest` is of builds on, and those they build on in turn,
/// each once, nearest first. `find` has the manifest of a package that's here.
pub(super) fn uses<'a>(manifest: &'a Manifest, find: impl Fn(&str) -> Option<&'a Manifest>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    let mut next = vec![manifest];
    let mut at = 0;
    while let Some(m) = next.get(at).copied() {
        at += 1;
        for d in &m.dependencies {
            if d.slug != manifest.slug && !out.contains(&d.slug.as_str()) {
                out.push(&d.slug);
                next.extend(find(&d.slug));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use wanderdelve_source::manifest::Dependency;

    fn holds(records: &[&str], lands: &[&str], assets: &[&str]) -> Holds {
        let all = |of: &[&str]| of.iter().map(|s| s.to_string()).collect();
        Holds {
            records: all(records),
            lands: all(lands),
            assets: all(assets),
            ..Holds::default()
        }
    }

    #[test]
    fn a_package_is_grouped_by_what_it_holds() {
        let of = |h: Holds| Group::of(Some(&h));
        assert_eq!(of(holds(&["creatures", "world"], &["main"], &[])), Group::Worlds);
        assert_eq!(of(holds(&["items", "npcs"], &["main"], &["lore"])), Group::Lands);
        assert_eq!(of(holds(&["classes", "items"], &[], &[])), Group::Rules);
        assert_eq!(of(holds(&["loot-tables"], &[], &["icons"])), Group::Creatures);
        assert_eq!(of(holds(&["structures"], &[], &[])), Group::Looks);
        assert_eq!(of(holds(&[], &[], &["sounds"])), Group::Looks);
        assert_eq!(of(Holds::default()), Group::Empty);
        assert_eq!(Group::of(None), Group::Unread);
    }

    #[test]
    fn groups_come_in_order_without_empty_ones() {
        let items = [(1, Group::Looks), (2, Group::Worlds), (3, Group::Looks)];
        let got = grouped(&items, |i| i.1);
        assert_eq!(
            got,
            [
                (Group::Worlds, vec![&items[1]]),
                (Group::Looks, vec![&items[0], &items[2]]),
            ]
        );
    }

    #[test]
    fn a_world_uses_what_its_packages_use_each_once() {
        let package = |slug: &str, on: &[&str]| {
            let mut m = Manifest::new(slug, slug);
            m.dependencies = on
                .iter()
                .map(|s| Dependency {
                    slug: s.to_string(),
                    version: Some("0.1.0".parse().unwrap()),
                    hash: None,
                })
                .collect();
            m
        };
        let here = [
            package("hills", &["trees", "gone"]),
            // Round in a circle, as no release can be.
            package("trees", &["hills", "ours"]),
        ];
        let world = package("ours", &["hills", "trees"]);
        let find = |slug: &str| here.iter().find(|m| m.slug == slug);
        assert_eq!(uses(&world, find), ["hills", "trees", "gone"]);
    }
}
