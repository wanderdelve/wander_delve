//! Entries: what's in an equipment or bag slot, and the library of items and templates they name.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::{Enchanted, Item, Stats, is_zero, null_default, spread};

/// What's in an equipment or bag slot: a written item, by its id, or one rolled from a template,
/// with how many there are in a stack.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub item: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rolled: Option<Rolled>,
    /// 1 when left out.
    #[serde(skip_serializing_if = "is_zero")]
    pub count: i64,
    /// The scroll gear was enchanted with, by its id, whose enchant it adds.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub enchant: String,
    /// How many points of durability gear has lost (durability.rs).
    #[serde(skip_serializing_if = "is_zero")]
    pub worn: i64,
}

/// Gear rolled from a template. What it has is worked out from these whenever it's read
/// (Library::resolve), so changing the template or the budget changes it: its name and colors are
/// the template's at those places in its lists, and its stats share its budget by the template's
/// weights.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rolled {
    pub template: String,
    pub item_level: i64,
    pub quality: String,
    #[serde(deserialize_with = "null_default")]
    pub stats: Vec<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub name: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub colors: i64,
}

/// A pattern gear is rolled from, as its collection file has it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Template {
    pub id: String,
    #[serde(deserialize_with = "null_default")]
    pub names: Vec<String>,
    pub slot: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub armor_type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub weapon_type: String,
    #[serde(skip_serializing_if = "super::is_zero_f64")]
    pub speed: f64,
    /// A caster weapon, as an item's caster.
    #[serde(skip_serializing_if = "super::is_false")]
    pub caster: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The colours its items' icons are drawn in, as an item's.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "null_default")]
    pub icon_colors: Vec<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub required_level: i64,
    pub levels: [i64; 2],
    #[serde(deserialize_with = "null_default")]
    pub qualities: Stats,
    #[serde(deserialize_with = "null_default")]
    pub stats: Stats,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "null_default")]
    pub colors: Vec<Vec<String>>,
}

/// Primary stats, which a template's `primary` weight goes to.
pub const PRIMARIES: &[&str] = &["strength", "agility", "intellect"];
/// Secondary ratings, which a template's `secondary` weight goes to.
pub const SECONDARIES: &[&str] = &["critRating", "hasteRating", "masteryRating", "versatilityRating"];

/// What an entry reads as when the item or template it names isn't in the world any more: kept, so
/// it can be destroyed or come back, but worn nowhere and worth nothing.
pub const LOST: &str = "Lost item";

/// The world's items and templates, by full id, <collection>/<id>. A reference to one is a full
/// id, or a bare id, which means the first collection's with it that add_items or add_templates
/// was given.
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub items: HashMap<String, Item>,
    pub templates: HashMap<String, Template>,
    /// Bare id to full id.
    item_ids: HashMap<String, String>,
    template_ids: HashMap<String, String>,
}

impl Library {
    /// Puts a collection's items in the library, each given its full id. A bare id already taken
    /// by an earlier collection keeps meaning that one.
    pub fn add_items(&mut self, collection: &str, list: Vec<Item>) {
        for mut it in list {
            let bare = std::mem::take(&mut it.id);
            it.id = format!("{collection}/{bare}");
            self.item_ids.entry(bare).or_insert_with(|| it.id.clone());
            self.items.insert(it.id.clone(), it);
        }
    }

    /// Puts other packages' items in the library as they are, each id already `<slug>:<id>`. A
    /// bare id never means one of them.
    pub fn add_others(&mut self, list: Vec<Item>) {
        for it in list {
            self.items.insert(it.id.clone(), it);
        }
    }

    /// Does for templates what add_others does for items.
    pub fn add_other_templates(&mut self, list: Vec<Template>) {
        for t in list {
            self.templates.insert(t.id.clone(), t);
        }
    }

    /// Does for templates what add_items does for items.
    pub fn add_templates(&mut self, collection: &str, list: Vec<Template>) {
        for mut t in list {
            let bare = std::mem::take(&mut t.id);
            t.id = format!("{collection}/{bare}");
            self.template_ids.entry(bare).or_insert_with(|| t.id.clone());
            self.templates.insert(t.id.clone(), t);
        }
    }

    /// The full id a reference to an item means, or the reference itself when it means none.
    pub fn item_id<'a>(&'a self, reference: &'a str) -> &'a str {
        if self.items.contains_key(reference) {
            return reference;
        }
        self.item_ids.get(reference).map_or(reference, String::as_str)
    }

    /// The full id a reference to a template means, or the reference itself.
    pub fn template_id<'a>(&'a self, reference: &'a str) -> &'a str {
        if self.templates.contains_key(reference) {
            return reference;
        }
        self.template_ids.get(reference).map_or(reference, String::as_str)
    }

    /// The item a reference means, if there's one.
    pub fn item(&self, reference: &str) -> Option<&Item> {
        self.items.get(self.item_id(reference))
    }

    /// The item an entry is, and whether the world has what it names. One it hasn't is a poor item
    /// named LOST, with no slot.
    pub fn resolve(&self, e: &Entry) -> (Item, bool) {
        let (mut it, known) = self.resolve_named(e);
        if let Some(scroll) = self.item(&e.enchant)
            && known
            && !e.enchant.is_empty()
            && let Some(en) = &scroll.enchant
        {
            it.enchanted = Some(Enchanted {
                scroll: scroll.name.clone(),
                stats: en.stats.clone(),
            });
        }
        (it, known)
    }

    fn resolve_named(&self, e: &Entry) -> (Item, bool) {
        let lost = |id: &str, item_level| Item {
            id: id.to_string(),
            name: LOST.to_string(),
            quality: "poor".to_string(),
            item_level,
            ..Item::default()
        };
        let Some(r) = &e.rolled else {
            return match self.item(&e.item) {
                Some(it) => (it.clone(), true),
                None => (lost(&e.item, 1), false),
            };
        };
        let Some(t) = self.templates.get(self.template_id(&r.template)) else {
            return (lost("", r.item_level), false);
        };
        let mut it = Item {
            id: format!("rolled:{}", t.id),
            quality: r.quality.clone(),
            item_level: r.item_level,
            required_level: t.required_level,
            slot: t.slot.clone(),
            armor_type: t.armor_type.clone(),
            weapon_type: t.weapon_type.clone(),
            speed: t.speed,
            caster: t.caster,
            icon: t.icon.clone(),
            icon_colors: t.icon_colors.clone(),
            ..Item::default()
        };
        if !t.names.is_empty() {
            it.name = t.names[r.name.clamp(0, t.names.len() as i64 - 1) as usize].clone();
        }
        if !t.colors.is_empty() {
            it.colors = t.colors[r.colors.clamp(0, t.colors.len() as i64 - 1) as usize].clone();
        }
        it.stats = spread(it.budget(), &t.weights(&r.stats), &t.id);
        (it, true)
    }
}

impl Template {
    /// How a rolled item's stats share its budget: each takes its own weight in the template, or
    /// its kind's (primary or secondary), split among those of that kind it rolled.
    fn weights(&self, stats: &[String]) -> Stats {
        let kind = |stat: &str| -> String {
            if self.stats.contains_key(stat) {
                return stat.to_string();
            }
            if PRIMARIES.contains(&stat) {
                return "primary".to_string();
            }
            if SECONDARIES.contains(&stat) {
                return "secondary".to_string();
            }
            String::new()
        };
        let mut of: BTreeMap<String, i64> = BTreeMap::new();
        for stat in stats {
            *of.entry(kind(stat)).or_default() += 1;
        }
        let mut out = Stats::new();
        for stat in stats {
            let k = kind(stat);
            if !k.is_empty() {
                let w = self.stats.get(&k).copied().unwrap_or(0.0);
                *out.entry(stat.clone()).or_default() += w / of[&k] as f64;
            }
        }
        out
    }
}

impl Entry {
    /// How many the entry holds: its count, or 1.
    pub fn counted(&self) -> i64 {
        self.count.max(1)
    }

    /// Whether two entries are the same item, so they can stack.
    pub fn same(&self, o: &Entry) -> bool {
        if self.rolled.is_some() || o.rolled.is_some() {
            return false; // rolled gear doesn't stack
        }
        !self.item.is_empty() && self.item == o.item && self.enchant == o.enchant
    }
}

impl Item {
    /// How many of the item fit in one bag slot.
    pub fn stack_of(&self) -> i64 {
        if self.slots > 0 {
            return 1; // a bag
        }
        self.stack.max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_written() {
        let mut lib = Library::default();
        lib.items.insert(
            "wrap0001".into(),
            Item {
                id: "wrap0001".into(),
                name: "Initiate's Wraps".into(),
                quality: "common".into(),
                item_level: 25,
                slot: "chest".into(),
                ..Item::default()
            },
        );
        let (it, ok) = lib.resolve(&Entry {
            item: "wrap0001".into(),
            ..Entry::default()
        });
        assert!(ok && it.name == "Initiate's Wraps", "a written item: {it:?} {ok}");
        let (it, ok) = lib.resolve(&Entry {
            item: "gone0001".into(),
            ..Entry::default()
        });
        assert!(
            !ok && it.name == LOST && it.slot.is_empty(),
            "an item the world hasn't got: {it:?} {ok}"
        );
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn stats(list: &[(&str, f64)]) -> Stats {
        list.iter().map(|&(k, v)| (k.to_string(), v)).collect()
    }

    #[test]
    fn resolve_rolled() {
        let sword = Template {
            id: "swrd0001".into(),
            names: strings(&["Worn Shortsword", "Militia Sword"]),
            slot: "oneHand".into(),
            weapon_type: "sword".into(),
            stats: stats(&[("primary", 2.0), ("stamina", 2.0), ("secondary", 1.0)]),
            colors: vec![strings(&["#9a9ea4", "#6b4a2e"]), strings(&["#7a7e84", "#3a2a1a"])],
            icon: "broadsword".into(),
            icon_colors: strings(&["#c0c8d0"]),
            ..Template::default()
        };
        let mut lib = Library::default();
        lib.templates.insert("swrd0001".into(), sword);
        let r = Rolled {
            template: "swrd0001".into(),
            item_level: 300,
            quality: "uncommon".into(),
            stats: strings(&["agility", "stamina", "critRating", "hasteRating"]),
            name: 1,
            colors: 1,
        };
        let e = Entry {
            rolled: Some(r),
            ..Entry::default()
        };
        let (it, ok) = lib.resolve(&e);
        assert!(
            ok && it.name == "Militia Sword"
                && it.colors[0] == "#7a7e84"
                && it.slot == "oneHand"
                && it.weapon_type == "sword"
                && it.icon == "broadsword"
                && it.icon_colors == ["#c0c8d0"],
            "a rolled sword: {it:?} {ok}"
        );
        // Agility and stamina take 2 parts each, and the two ratings half a part each, of the budget.
        let budget = it.budget();
        let at = |k: &str| it.stats.get(k).copied().unwrap_or(0.0);
        assert!(
            (super::super::spent(&it.stats) - budget).abs() <= 2.0
                && at("agility") == at("stamina")
                && (at("agility") - 4.0 * at("critRating")).abs() <= 2.0,
            "its stats: {:?} of {budget}",
            it.stats
        );
        // Its numbers follow its template.
        lib.templates.get_mut("swrd0001").unwrap().names[1] = "Guard's Sword".into();
        assert_eq!(
            lib.resolve(&e).0.name,
            "Guard's Sword",
            "after the template changed"
        );
        lib.templates.remove("swrd0001");
        let (it, ok) = lib.resolve(&e);
        assert!(!ok && it.name == LOST, "with its template gone: {it:?} {ok}");
    }

    #[test]
    fn entries_stack() {
        let item = |id: &str, count| Entry {
            item: id.into(),
            count,
            ..Entry::default()
        };
        assert!(
            item("pelt0001", 0).same(&item("pelt0001", 3)) && !item("pelt0001", 0).same(&item("pelt0002", 0)),
            "written items stack only with their own"
        );
        let rolled = || Entry {
            rolled: Some(Rolled {
                template: "a".into(),
                ..Rolled::default()
            }),
            ..Entry::default()
        };
        assert!(!rolled().same(&rolled()), "rolled gear stacks");
    }

    /// Bare ids mean the first collection's item or template with them, and full ids their own.
    /// Another package's items are only ever named by their full ids.
    #[test]
    fn references_by_bare_and_full_ids() {
        let item = |id: &str, name: &str| Item {
            id: id.into(),
            name: name.into(),
            ..Item::default()
        };
        let mut lib = Library::default();
        lib.add_items("world", vec![item("pelt0001", "Pelt")]);
        lib.add_items(
            "more",
            vec![item("pelt0001", "More Pelt"), item("fang0001", "Fang")],
        );
        lib.add_others(vec![item("stock-gameplay:hide0001", "Hide")]);
        assert_eq!(lib.item("pelt0001").unwrap().name, "Pelt");
        assert_eq!(lib.item("more/pelt0001").unwrap().name, "More Pelt");
        assert_eq!(lib.item_id("fang0001"), "more/fang0001");
        assert_eq!(lib.item_id("none0001"), "none0001");
        assert_eq!(lib.item("stock-gameplay:hide0001").unwrap().name, "Hide");
        assert!(lib.item("hide0001").is_none());
        lib.add_templates(
            "world",
            vec![Template {
                id: "cap0001".into(),
                ..Template::default()
            }],
        );
        assert_eq!(lib.template_id("cap0001"), "world/cap0001");
    }
}
