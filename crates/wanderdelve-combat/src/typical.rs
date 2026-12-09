//! The gear the simulator wears (typical.go): by default what a character of its level really
//! wears (items' green share), uncommons in some slots and commons in the rest; or a whole set of
//! one quality, at an item level near the character's own.

use std::collections::BTreeMap;

use serde::Deserialize;
use wanderdelve_rules::combat::{Build, Class};
use wanderdelve_rules::items::{
    Item, TWO_HANDED, TYPICAL_SLOTS, TypicalSpreader, is_weapon, item_level_for, worn_greens,
};

use crate::gear::{armor_for, gear_for};

/// What typical gear to wear.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Typical {
    /// The whole set's quality, or empty for the gear worn at the level.
    pub quality: String,
    /// How many item levels the items are above the gear for the character's level.
    pub levels: i64,
    /// Slots it wears something in. The weapon slots come from what its class and build hold.
    pub slots: Vec<String>,
    /// What it holds, by weapon type, in place of what its class and build hold. "none" holds
    /// nothing there.
    pub weapon: String,
    pub offhand: String,
    /// The weights the secondary ratings share their third of each budget by, as a rotations
    /// file's gear focus gives them. Left out, crit and haste share it alike.
    pub focus: BTreeMap<String, f64>,
}

const ARMOR_SLOTS: &[&str] = &[
    "head",
    "shoulders",
    "chest",
    "wrists",
    "hands",
    "waist",
    "legs",
    "feet",
];

fn or(a: &str, b: &str) -> String {
    if a.is_empty() { b } else { a }.to_string()
}

/// A set of typical gear for a class, build and level. A third of each uncommon or better item's
/// budget goes to the class's first primary stat, a third to stamina, and a third to the secondary
/// ratings by the focus, or a sixth each to crit and haste with none. Commons carry no stats. With
/// no quality, it's the gear worn at the level: uncommons in as many slots as worn_greens says,
/// and commons in the rest.
pub fn typical_gear(class: &Class, b: &Build, level: i64, t: &Typical) -> Vec<Item> {
    let quality = or(&t.quality, "uncommon");
    let ilvl = (item_level_for(level) + t.levels).max(1);
    let primary = class.primary_stats.first().cloned().unwrap_or_default();
    let armor = armor_for(class, level);
    let mut out: Vec<Item> = Vec::new();
    let mut add = |mut it: Item| {
        it.quality = quality.clone();
        it.item_level = ilvl;
        it.id = "typical".to_string();
        it.name = format!("Typical {}", it.slot);
        out.push(it);
    };
    let slots: Vec<String> = if t.slots.is_empty() {
        TYPICAL_SLOTS.iter().map(|s| s.to_string()).collect()
    } else {
        t.slots.clone()
    };
    for slot in &slots {
        let mut it = Item {
            slot: slot.clone(),
            ..Item::default()
        };
        if ARMOR_SLOTS.contains(&slot.as_str()) {
            it.armor_type = armor.clone();
        }
        add(it);
    }
    let (main, off) = gear_for(class, b, level);
    let main = or(&t.weapon, &main);
    let mut off = or(&t.offhand, &off);
    if !class.offhands_for(&b.specialization, level).contains(&off) {
        off = "none".to_string(); // it can't hold that there
    }
    let two_handed = TWO_HANDED.contains(&main.as_str());
    if two_handed {
        off = "none".to_string();
    }
    // A class whose first primary stat is intellect holds caster weapons.
    let caster = primary == "intellect";
    if !(main.is_empty() || main == "none") {
        add(Item {
            slot: if two_handed { "twoHand" } else { "mainHand" }.to_string(),
            weapon_type: main.clone(),
            caster,
            ..Item::default()
        });
    }
    if !off.is_empty() && off != "none" {
        add(Item {
            slot: "offHand".to_string(),
            caster: caster && is_weapon(&off),
            weapon_type: off,
            ..Item::default()
        });
    }
    // Worn gear has commons where it has no uncommons yet.
    if t.quality.is_empty() {
        let slots: Vec<&str> = out.iter().map(|it| it.slot.as_str()).collect();
        let greens = worn_greens(level, &slots);
        for (it, green) in out.iter_mut().zip(greens) {
            if !green {
                it.quality = "common".to_string();
            }
        }
    }
    let mut spreader = TypicalSpreader::new(&primary, t.focus.clone());
    for it in &mut out {
        if it.quality != "common" {
            it.stats = spreader.stats(it.budget());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use wanderdelve_rules::combat::{ArmorAllowed, Class};

    use super::*;

    fn fighter(armor: &str) -> Class {
        Class {
            primary_stats: vec!["strength".to_string()],
            weapons: vec!["greatsword".to_string()],
            armor: vec![ArmorAllowed {
                r#type: armor.to_string(),
                level: 1,
            }],
            ..Class::default()
        }
    }

    #[test]
    fn a_caster_holds_a_caster_weapon() {
        let mut caster = Class {
            primary_stats: vec!["intellect".to_string()],
            weapons: vec!["staff".to_string()],
            ..Class::default()
        };
        let held = |c: &Class| {
            typical_gear(c, &Build::default(), 60, &Typical::default())
                .pop()
                .unwrap()
        };
        let w = held(&caster);
        assert!(w.caster && w.weapon_type == "staff", "a caster holds {w:?}");
        caster.primary_stats = vec!["strength".to_string()];
        assert!(!held(&caster).caster);
    }

    /// The sim wears the gear worn at its level: whites at level 1, uncommons in a growing share of
    /// its slots after, all of them from 20, unless it's asked for a whole set of a quality.
    #[test]
    fn the_sim_wears_the_gear_worn_at_its_level() {
        let c = fighter("leather");
        let greens = |level: i64, t: &Typical| {
            let (mut n, mut all) = (0, 0);
            for it in typical_gear(&c, &Build::default(), level, t) {
                if it.quality == "uncommon" {
                    n += 1;
                    assert!(!it.stats.is_empty(), "an uncommon with no stats");
                } else {
                    assert!(it.stats.is_empty(), "a common with stats");
                }
                all += 1;
            }
            (n, all)
        };
        assert_eq!(greens(1, &Typical::default()).0, 0);
        let (n, all) = greens(10, &Typical::default());
        assert!(n > 0 && n < all, "level 10 wears {n} uncommons of {all}");
        let (n, all) = greens(20, &Typical::default());
        assert_eq!(n, all);
        let whole = Typical {
            quality: "uncommon".to_string(),
            ..Typical::default()
        };
        let (n, all) = greens(1, &whole);
        assert_eq!(n, all);
        // The weapon's the first uncommon.
        for it in typical_gear(&c, &Build::default(), 4, &Typical::default()) {
            assert_eq!(
                it.slot == "twoHand",
                it.quality == "uncommon",
                "level 4: its {} is {}",
                it.slot,
                it.quality
            );
        }
    }

    /// A gear focus moves the secondary third onto its ratings, leaving the primary stat and
    /// stamina be.
    #[test]
    fn a_focus_leans_the_gears_secondaries() {
        let c = fighter("plate");
        let sum = |t: &Typical| {
            let mut out: BTreeMap<String, f64> = BTreeMap::new();
            for it in typical_gear(&c, &Build::default(), 60, t) {
                for (stat, n) in it.stats {
                    *out.entry(stat).or_default() += n;
                }
            }
            out
        };
        let get = |m: &BTreeMap<String, f64>, k: &str| m.get(k).copied().unwrap_or(0.0);
        let plain = sum(&Typical::default());
        let mastery = sum(&Typical {
            focus: BTreeMap::from([("masteryRating".to_string(), 1.0)]),
            ..Typical::default()
        });
        assert_eq!(get(&mastery, "critRating"), 0.0);
        assert_eq!(get(&mastery, "hasteRating"), 0.0);
        let d = get(&mastery, "masteryRating") - get(&plain, "critRating") - get(&plain, "hasteRating");
        assert!((-1.0..=1.0).contains(&d), "mastery {mastery:?}, plain {plain:?}");
        assert_eq!(get(&mastery, "strength"), get(&plain, "strength"));
        assert_eq!(get(&mastery, "stamina"), get(&plain, "stamina"));
    }
}
