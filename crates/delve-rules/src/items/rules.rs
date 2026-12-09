//! The game's gear vocabulary, with the budget numbers, as the client's items/gearRules.json holds
//! it, so the client's lists come from here: rules_json writes data/stock/gear-rules.json, byte for
//! byte.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::{
    BUDGET_OFFSET, BUDGET_SCALE, BUDGET_SHARE, ITEM_LEVELS_PER_LEVEL, MOST_SECONDARIES, PRIMARIES,
    SECONDARIES, SLOT_SHARE, STAT_COST, TIER_STEP, budget_growth,
};

/// Where gear is worn, in the order a character window lists them.
pub const EQUIPMENT_SLOTS: &[&str] = &[
    "head",
    "neck",
    "shoulders",
    "back",
    "chest",
    "wrists",
    "hands",
    "waist",
    "legs",
    "feet",
    "finger1",
    "finger2",
    "trinket1",
    "trinket2",
    "mainHand",
    "offHand",
];
/// Qualities, worst first.
pub const QUALITIES: &[&str] = &["poor", "common", "uncommon", "rare", "epic"];
/// Armor types, lightest first.
pub const ARMOR_TYPES: &[&str] = &["cloth", "leather", "chain", "plate"];
/// What a character can hold in one hand, as client/src/character/weapons.js draws them.
pub const ONE_HANDED: &[&str] = &["sword", "axe", "mace", "dagger", "fist", "wand"];
/// What a character holds in two hands.
pub const TWO_HANDED: &[&str] = &[
    "greatsword",
    "greataxe",
    "maul",
    "polearm",
    "staff",
    "bow",
    "crossbow",
    "gun",
];
/// The weapons you shoot.
pub const RANGED: &[&str] = &["bow", "crossbow", "gun"];
/// What a character can hold in its off hand.
pub const OFF_HANDS: &[&str] = &["shield", "orb", "sword", "axe", "mace", "dagger", "fist"];

/// A JSON value as Go's encoding/json writes it: maps with their keys sorted, and numbers as
/// strconv's shortest form, with no ".0" on whole ones.
enum Json {
    Num(f64),
    List(&'static [&'static str]),
    Map(BTreeMap<&'static str, Json>),
}

fn table(list: &[(&'static str, f64)]) -> Json {
    Json::Map(list.iter().map(|&(k, v)| (k, Json::Num(v))).collect())
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Json {
    /// Writes it as json.MarshalIndent does with no prefix and two spaces.
    fn write(&self, out: &mut String, depth: usize) {
        let pad = |out: &mut String, depth: usize| {
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
        };
        match self {
            // Rust's shortest form matches Go's for the numbers here: none is under 1e-6 or 1e21
            // and up, where Go turns to exponents.
            Json::Num(n) => {
                let _ = write!(out, "{n}");
            }
            Json::List([]) => out.push_str("[]"),
            Json::List(list) => {
                out.push('[');
                for (i, s) in list.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    pad(out, depth + 1);
                    quote(out, s);
                }
                pad(out, depth);
                out.push(']');
            }
            Json::Map(map) if map.is_empty() => out.push_str("{}"),
            Json::Map(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    pad(out, depth + 1);
                    quote(out, k);
                    out.push_str(": ");
                    v.write(out, depth + 1);
                }
                pad(out, depth);
                out.push('}');
            }
        }
    }
}

/// What the client needs to know about gear, as gearRules.json holds it.
pub fn rules_json() -> String {
    let most: Vec<(&'static str, f64)> = MOST_SECONDARIES.iter().map(|&(q, n)| (q, n as f64)).collect();
    let rules = Json::Map(BTreeMap::from([
        ("equipmentSlots", Json::List(EQUIPMENT_SLOTS)),
        ("qualities", Json::List(QUALITIES)),
        ("armorTypes", Json::List(ARMOR_TYPES)),
        ("oneHanded", Json::List(ONE_HANDED)),
        ("twoHanded", Json::List(TWO_HANDED)),
        ("offHands", Json::List(OFF_HANDS)),
        ("primaries", Json::List(PRIMARIES)),
        ("secondaries", Json::List(SECONDARIES)),
        ("statCost", table(STAT_COST)),
        ("slotShare", table(SLOT_SHARE)),
        ("budgetShare", table(BUDGET_SHARE)),
        (
            "budget",
            table(&[
                ("scale", BUDGET_SCALE),
                ("growth", budget_growth()),
                ("offset", BUDGET_OFFSET),
            ]),
        ),
        ("itemLevelsPerLevel", Json::Num(ITEM_LEVELS_PER_LEVEL as f64)),
        ("tierStep", Json::Num(TIER_STEP as f64)),
        ("mostSecondaries", table(&most)),
    ]));
    let mut out = String::new();
    rules.write(&mut out, 0);
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_rules_are_current() {
        let have = include_str!("../../../../data/stock/gear-rules.json");
        assert!(
            have == rules_json(),
            "data/stock/gear-rules.json differs from rules_json:\n{}",
            rules_json()
        );
    }
}
