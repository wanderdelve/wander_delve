//! What each release of a package changed the ids of, for characters to keep what they had: a
//! record a release, in `records/upgrades/`, mapping something a character has, by its old id, to
//! what it gets for it.

use std::collections::BTreeMap;

use serde::Deserialize;
use wanderdelve_protocol::things::ThingKind;
use wanderdelve_source::manifest::Version;

use crate::source::Source;

/// One thing a character's given for one it had.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Give {
    Item {
        item: String,
        #[serde(default = "one")]
        count: i64,
    },
    Gold {
        gold: i64,
    },
    Quest {
        quest: String,
    },
    Flag {
        flag: String,
    },
    Recipe {
        recipe: String,
    },
}

fn one() -> i64 {
    1
}

/// A map from old ids to what's given for each.
pub type Map = BTreeMap<String, Vec<Give>>;

/// What one release of a package changed, its ids named as the World names things.
#[derive(Debug, Clone, PartialEq)]
pub struct Upgrades {
    /// The package that made the changes.
    pub package: String,
    pub version: Version,
    pub items: Map,
    pub quests: Map,
    pub flags: Map,
    pub recipes: Map,
}

impl Upgrades {
    /// Its map of things of `kind`, if it maps that kind: items, quests, flags and recipes.
    pub fn map(&self, kind: ThingKind) -> Option<&Map> {
        match kind {
            ThingKind::Item => Some(&self.items),
            ThingKind::Quest => Some(&self.quests),
            ThingKind::Flag => Some(&self.flags),
            ThingKind::Recipe => Some(&self.recipes),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Raw {
    version: String,
    #[serde(default)]
    items: Map,
    #[serde(default)]
    quests: Map,
    #[serde(default)]
    flags: Map,
    #[serde(default)]
    recipes: Map,
}

/// Every package's upgrades, in order of package and then version, leaving out what can't be
/// read.
pub(crate) fn read_upgrades(source: &Source) -> Vec<Upgrades> {
    let own = source
        .own_records("upgrades")
        .into_iter()
        .map(|(id, v)| (source.slug.as_str(), id, v));
    let others = source.others_records("upgrades");
    let mut out = Vec::new();
    for (slug, id, v) in own.chain(others) {
        let raw = match serde_json::from_value::<Raw>(v) {
            Ok(raw) => raw,
            Err(e) => {
                tracing::warn!("worlds: skipping upgrades {slug}:{id}: {e}");
                continue;
            }
        };
        let Ok(version) = raw.version.parse::<Version>() else {
            tracing::warn!("worlds: skipping upgrades {slug}:{id}: its version isn't major.minor");
            continue;
        };
        let seen = |map: Map, qualify: bool| -> Map {
            map.into_iter()
                .map(|(old, gives)| {
                    let old = if qualify { source.as_seen(slug, &old) } else { old };
                    let gives = gives.into_iter().map(|g| given_seen(source, slug, g)).collect();
                    (old, gives)
                })
                .collect()
        };
        out.push(Upgrades {
            package: slug.to_string(),
            version,
            items: seen(raw.items, true),
            quests: seen(raw.quests, true),
            flags: seen(raw.flags, true),
            recipes: seen(raw.recipes, false),
        });
    }
    out.sort_by(|a, b| (&a.package, a.version).cmp(&(&b.package, b.version)));
    out
}

/// A give of package `slug`'s, naming what it gives as the World names it. A recipe is named
/// within its profession, so it stays as it is.
fn given_seen(source: &Source, slug: &str, g: Give) -> Give {
    match g {
        Give::Item { item, count } => Give::Item {
            item: source.as_seen(slug, &item),
            count,
        },
        Give::Quest { quest } => Give::Quest {
            quest: source.as_seen(slug, &quest),
        },
        Give::Flag { flag } => Give::Flag {
            flag: source.as_seen(slug, &flag),
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn an_upgrade_maps_items_quests_flags_and_recipes_by_kind() {
        use wanderdelve_protocol::things::ThingKind;
        let map = |id: &str| Map::from([(id.to_string(), vec![Give::Gold { gold: 1 }])]);
        let u = Upgrades {
            package: "p".into(),
            version: "1.0".parse().unwrap(),
            items: map("i"),
            quests: map("q"),
            flags: map("f"),
            recipes: map("r"),
        };
        let mapped: Vec<(ThingKind, String)> = ThingKind::ALL
            .into_iter()
            .filter_map(|k| Some((k, u.map(k)?.keys().next()?.clone())))
            .collect();
        assert_eq!(
            mapped,
            [
                (ThingKind::Item, "i".into()),
                (ThingKind::Quest, "q".into()),
                (ThingKind::Flag, "f".into()),
                (ThingKind::Recipe, "r".into()),
            ]
        );
    }

    #[test]
    fn a_give_with_two_things_is_refused() {
        for raw in [
            r#"{"item": "x", "gold": 5}"#,
            r#"{"gold": 5, "quest": "q"}"#,
            r#"{"item": "x", "count": 2, "flag": "f"}"#,
            r#"{"recipe": "r", "extra": 1}"#,
        ] {
            assert!(serde_json::from_str::<Give>(raw).is_err(), "{raw} read");
        }
        let item: Give = serde_json::from_str(r#"{"item": "x", "count": 2}"#).unwrap();
        assert_eq!(
            item,
            Give::Item {
                item: "x".into(),
                count: 2
            }
        );
        assert_eq!(
            serde_json::from_str::<Give>(r#"{"gold": 5}"#).unwrap(),
            Give::Gold { gold: 5 }
        );
    }

    use super::*;
    use crate::testworld::TestWorld;

    #[test]
    fn a_world_reads_its_packages_upgrades_in_order_of_version() {
        let (_dir, source) = TestWorld::new("{}", &[])
            .record(
                "upgrades",
                "0-10",
                r#"{"id": "0-10", "version": "0.10", "flags": {"rang": [{"flag": "rang-the-bell"}]}}"#,
            )
            .record(
                "upgrades",
                "0-4",
                r#"{"id": "0-4", "version": "0.4", "items": {"old-gem": [{"item": "iron-bar", "count": 3},
                    {"gold": 10000}, {"item": "stock-gameplay:bread"}], "dust": []},
                    "recipes": {"old-blade": [{"recipe": "blade"}]}}"#,
            )
            .record("upgrades", "0-5", r#"{"id": "0-5", "version": "five"}"#)
            .source();
        let all = read_upgrades(&source);
        assert_eq!(
            all.iter().map(|u| u.version.to_string()).collect::<Vec<_>>(),
            ["0.4", "0.10"],
            "one whose version can't be read is left out"
        );
        let first = &all[0];
        assert_eq!(first.package, source.slug);
        assert_eq!(
            first.items["old-gem"],
            [
                Give::Item {
                    item: "iron-bar".into(),
                    count: 3
                },
                Give::Gold { gold: 10000 },
                Give::Item {
                    item: "stock-gameplay:bread".into(),
                    count: 1
                }
            ]
        );
        assert_eq!(first.items["dust"], []);
        assert_eq!(
            first.recipes["old-blade"],
            [Give::Recipe {
                recipe: "blade".into()
            }]
        );
        assert_eq!(
            all[1].flags["rang"],
            [Give::Flag {
                flag: "rang-the-bell".into()
            }]
        );
    }

    #[test]
    fn another_package_s_upgrades_name_its_things_as_the_world_does() {
        let (_dir, source) = TestWorld::new("{}", &[]).source();
        let seen = given_seen(
            &source,
            "stock-gameplay",
            Give::Item {
                item: "bread".into(),
                count: 2,
            },
        );
        assert_eq!(
            seen,
            Give::Item {
                item: "stock-gameplay:bread".into(),
                count: 2
            }
        );
        let own = given_seen(
            &source,
            "stock-gameplay",
            Give::Recipe {
                recipe: "blade".into(),
            },
        );
        assert_eq!(
            own,
            Give::Recipe {
                recipe: "blade".into()
            }
        );
    }
}
