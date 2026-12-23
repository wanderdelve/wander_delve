//! What units wear: the weapons a class holds, gear's stats and armor, and what a look shows of
//! them (gear.go).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;
use serde_json::{Map, Value};
use wanderdelve_rules::combat::{Build, Class, Mod, Stats, StatusEffect, Weapon, sheet};
use wanderdelve_rules::items::{self, ARMOR_TYPES, Item, OFF_HANDS, ONE_HANDED, TWO_HANDED};

use crate::unit::Unit;

/// What a character can hold in one hand, "none" among them.
fn one_handed() -> Vec<&'static str> {
    let mut out = vec!["none"];
    out.extend_from_slice(ONE_HANDED);
    out
}

/// What a character can hold in its off hand, "none" among them.
fn off_hands() -> Vec<&'static str> {
    let mut out = vec!["none"];
    out.extend_from_slice(OFF_HANDS);
    out
}

/// The first kind in `from` that's among `among`, leaving out "none", or "".
fn first(from: &[String], among: &[&str]) -> String {
    from.iter()
        .find(|k| *k != "none" && among.contains(&k.as_str()))
        .cloned()
        .unwrap_or_default()
}

fn or(a: String, b: String) -> String {
    if a.is_empty() { b } else { a }
}

/// What a class holds at a build and level, for starting gear and the simulator: the class's first
/// choices that suit what its specialization's abilities ask for, or its starting gear if they ask
/// for nothing. A specialization's own off hands come before its starting gear. Empty if the class
/// holds nothing.
pub fn gear_for(class: &Class, b: &Build, level: i64) -> (String, String) {
    let offhands = class.offhands_for(&b.specialization, level);
    let (_, own) = own_offhands(class, b, level);
    let one = one_handed();
    let mut both = one.clone();
    both.extend_from_slice(TWO_HANDED);
    let mut main = first(&class.weapons, &both);
    let mut off = first(offhands, &off_hands());
    let start = &class.starting_gear;
    if one.contains(&start.weapon.as_str()) || TWO_HANDED.contains(&start.weapon.as_str()) {
        main = start.weapon.clone();
    }
    if !own && (start.offhand == "none" || offhands.contains(&start.offhand)) {
        off = start.offhand.clone();
    }
    if main.is_empty() {
        return (String::new(), String::new());
    }
    let one_hand = first(&class.weapons, &one);
    match wielding_of(class, b, level).as_str() {
        "twoHanded" => {
            main = or(first(&class.weapons, TWO_HANDED), main);
            off = "none".to_string();
        }
        "shield" => {
            main = or(one_hand, main);
            off = "shield".to_string();
        }
        "dual" => {
            main = or(one_hand, main);
            off = first(offhands, &one);
        }
        "oneHanded" => {
            main = or(one_hand, main);
            off = "none".to_string();
        }
        _ => {}
    }
    if off.is_empty() || TWO_HANDED.contains(&main.as_str()) {
        off = "none".to_string();
    }
    (main, off)
}

/// A specialization's own off hands, if it holds them at this level.
pub fn own_offhands<'a>(class: &'a Class, b: &Build, level: i64) -> (&'a [String], bool) {
    for s in &class.specializations {
        if s.id == b.specialization
            && let Some(off) = &s.offhands
            && level >= s.offhands_level
        {
            return (off, true);
        }
    }
    (&[], false)
}

/// What the abilities of a build's specialization, up to its level, ask a character to hold.
pub fn wielding_of(class: &Class, b: &Build, level: i64) -> String {
    for spec in &class.specializations {
        if spec.id != b.specialization {
            continue;
        }
        for id in &spec.abilities {
            let Some(ability) = class.ability(id) else {
                continue;
            };
            if ability.level > level {
                continue;
            }
            for need in &ability.requires {
                if !need.wielding.is_empty() {
                    return need.wielding.clone();
                }
            }
        }
    }
    String::new()
}

/// One slot's armor in a look (client/src/character/armor.js).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArmorPiece {
    pub r#type: String,
    pub style: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<String>,
}

/// The slots armor has a model for (ARMOR_SLOTS in armor.js).
pub const ARMOR_SLOTS: &[&str] = &["head", "shoulders", "chest", "hands", "legs", "feet"];

/// The armor a set of gear shows, by slot. Other slots have no model.
pub fn armor_look(gear: &[Item]) -> BTreeMap<String, ArmorPiece> {
    let mut out = BTreeMap::new();
    for it in gear {
        if !it.armor_type.is_empty() && ARMOR_SLOTS.contains(&it.slot.as_str()) {
            out.insert(
                it.slot.clone(),
                ArmorPiece {
                    r#type: it.armor_type.clone(),
                    style: "fine".to_string(),
                    colors: it.colors.clone(),
                },
            );
        }
    }
    out
}

/// The look's fields for what a set of gear holds: each hand's weapon type, and its colors if it
/// has them. None takes a field away.
pub fn weapons_look(gear: &[Item]) -> Vec<(String, Option<Value>)> {
    let (main, off) = held_weapons(gear);
    let mut weapon_colors = None;
    let mut offhand_colors = None;
    for it in gear {
        if it.colors.len() < 2 {
            continue;
        }
        match it.slot.as_str() {
            "mainHand" | "twoHand" => weapon_colors = Some(Value::from(it.colors.clone())),
            "offHand" => offhand_colors = Some(Value::from(it.colors.clone())),
            _ => {}
        }
    }
    vec![
        ("weapon".to_string(), Some(Value::from(main))),
        ("offhand".to_string(), Some(Value::from(off))),
        ("weaponColors".to_string(), weapon_colors),
        ("offhandColors".to_string(), offhand_colors),
    ]
}

/// The weapon types a set of gear shows in each hand, "none" where it holds nothing.
pub fn held_weapons(gear: &[Item]) -> (String, String) {
    let (mut main, mut off) = (String::new(), String::new());
    for it in gear {
        match it.slot.as_str() {
            "mainHand" | "twoHand" => main = it.weapon_type.clone(),
            "offHand" => off = it.weapon_type.clone(),
            _ => {}
        }
    }
    (or(main, "none".into()), or(off, "none".into()))
}

/// A humanoid look with fields set, None taking one away, or None if that leaves it as it was or
/// it isn't a humanoid's (Player.changeLook).
pub fn change_look(look: &Value, fields: &[(String, Option<Value>)]) -> Option<Value> {
    let Value::Object(map) = look else {
        return None;
    };
    if let Some(body) = map.get("body")
        && body != "humanoid"
    {
        return None;
    }
    let mut out: Map<String, Value> = map.clone();
    for (key, value) in fields {
        match value {
            None => {
                out.remove(key);
            }
            Some(v) => {
                out.insert(key.clone(), v.clone());
            }
        }
    }
    let out = Value::Object(out);
    (out != *look).then_some(out)
}

/// A look holding weapons, or None if that doesn't change it (Player.wear).
pub fn wear(look: &Value, main: &str, off: &str) -> Option<Value> {
    change_look(
        look,
        &[
            ("weapon".to_string(), Some(Value::from(main))),
            ("offhand".to_string(), Some(Value::from(off))),
            ("weaponColors".to_string(), None),
            ("offhandColors".to_string(), None),
        ],
    )
}

/// A look showing a character's armor and what its gear holds, unless it picked its own weapons,
/// or None if that doesn't change it (Player.wearGear).
pub fn wear_gear(look: &Value, gear: &[Item], own_weapons: bool) -> Option<Value> {
    let armor = serde_json::to_value(armor_look(gear)).unwrap_or(Value::Null);
    let mut fields = vec![("armor".to_string(), Some(armor))];
    if !own_weapons {
        fields.extend(weapons_look(gear));
    }
    change_look(look, &fields)
}

/// Whether a look came with a weapon of its own.
pub fn holds_own_weapon(look: &Value) -> bool {
    look.get("weapon")
        .and_then(Value::as_str)
        .is_some_and(|w| !w.is_empty() && w != "none")
}

/// The heaviest armor a class can wear at a level, or cloth.
pub fn armor_for(class: &Class, level: i64) -> String {
    let rank = |t: &str| ARMOR_TYPES.iter().position(|a| *a == t).map_or(-1, |i| i as i64);
    let mut best = "cloth".to_string();
    for a in &class.armor {
        if a.level <= level && rank(&a.r#type) > rank(&best) {
            best = a.r#type.clone();
        }
    }
    best
}

/// Whether a build casts through its weapons: the primary stat it uses is intellect, so any weapon
/// it holds gives spell power in place of damage, as a wand does for anyone.
pub fn casts_through_weapons(class: &Class, b: &Build) -> bool {
    class.primary_for(b) == "intellect"
}

/// Whether a unit casts through its weapons, by its class and build.
pub fn unit_casts_through_weapons(u: &Unit) -> bool {
    u.fighter.as_ref().is_some_and(|f| {
        f.class
            .as_ref()
            .is_some_and(|c| casts_through_weapons(c, &f.build))
    })
}

/// An item as a wielder holds it: a caster's weapon (casts_through_weapons) gives spell power.
pub fn as_held(it: &Item, caster: bool) -> Item {
    let mut it = it.clone();
    if caster && items::is_weapon(&it.weapon_type) {
        it.caster = true;
    }
    it
}

/// Puts gear on a unit: its stats and armor count with its statuses', and it swings its main
/// hand weapon, unless it's a caster, whose weapons give spell power (casts_through_weapons).
pub fn equip(u: &mut Unit, gear: &[Item]) {
    let caster = unit_casts_through_weapons(u);
    let held: Vec<Item> = gear.iter().map(|it| as_held(it, caster)).collect();
    let t = items::sum(&held);
    u.gear = t
        .stats
        .iter()
        .map(|(stat, n)| Mod {
            effect: Arc::new(StatusEffect {
                r#type: "stat".to_string(),
                stat: stat.clone(),
                add: *n,
                ..StatusEffect::default()
            }),
            stacks: 1,
            ..Mod::default()
        })
        .collect();
    u.base.weapon = Weapon::default();
    u.base.offhand = Weapon::default();
    if let Some(m) = t.main {
        u.base.weapon = Weapon {
            min: m.min,
            max: m.max,
            speed: m.speed,
        };
    }
    if let Some(o) = t.off {
        u.base.offhand = Weapon {
            min: o.min,
            max: o.max,
            speed: o.speed,
        };
    }
}

/// A unit's stats with its gear, and nothing else it holds, counted.
pub fn geared(u: &Unit) -> Stats {
    sheet(&u.base, &u.primary, &u.gear)
}

/// What a unit holds, for `wielding` conditions. Only players have gear: None for anything else,
/// and those conditions hold.
pub(crate) fn unit_wielding(u: &Unit) -> Option<Vec<String>> {
    if !u.player {
        return None;
    }
    Some(wielding(u.fighter.as_ref().map_or(&[][..], |f| &f.gear)))
}

/// What a set of gear holds, for `wielding` conditions: oneHanded, twoHanded, shield and dual,
/// which needs a weapon in both hands.
pub fn wielding(gear: &[Item]) -> Vec<String> {
    let mut out = Vec::new();
    let main = gear.iter().any(|it| it.slot == "mainHand");
    for it in gear {
        if it.slot == "twoHand" {
            out.push("twoHanded".to_string());
        } else if it.slot == "mainHand" {
            out.push("oneHanded".to_string());
        } else if it.slot == "offHand" && it.weapon_type == "shield" {
            out.push("shield".to_string());
        } else if it.slot == "offHand" && main && items::is_weapon(&it.weapon_type) {
            out.push("dual".to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A class that can hold anything, with a specialization for each way of holding things.
    fn armed_class() -> Class {
        serde_json::from_value(json!({
            "id": "armed",
            "weapons": ["sword", "axe", "greatsword", "maul"],
            "offhands": ["shield", "axe"],
            "abilities": [
                {"id": "plain"},
                {"id": "bash", "requires": [{"wielding": "shield"}]},
                {"id": "cleave", "requires": [{"wielding": "twoHanded"}]},
                {"id": "both", "requires": [{"wielding": "dual"}]},
                {"id": "single", "requires": [{"wielding": "oneHanded"}]}
            ],
            "specializations": [
                {"id": "wall", "abilities": ["plain", "bash"]},
                {"id": "great", "abilities": ["cleave"]},
                {"id": "twin", "abilities": ["both"]},
                {"id": "duel", "abilities": ["single"]},
                {"id": "free", "abilities": ["plain"]}
            ]
        }))
        .unwrap()
    }

    fn build(spec: &str) -> Build {
        Build {
            specialization: spec.to_string(),
            ..Build::default()
        }
    }

    fn holds(class: &Class, spec: &str, level: i64) -> (String, String) {
        gear_for(class, &build(spec), level)
    }

    #[test]
    fn gear_suits_the_specialization() {
        let class = armed_class();
        for (spec, main, off) in [
            ("", "sword", "shield"),
            ("free", "sword", "shield"),
            ("wall", "sword", "shield"),
            ("great", "greatsword", "none"),
            ("twin", "sword", "axe"),
            ("duel", "sword", "none"),
        ] {
            assert_eq!(
                holds(&class, spec, 20),
                (main.to_string(), off.to_string()),
                "{spec:?}"
            );
        }
    }

    #[test]
    fn gear_leaves_the_off_hand_empty_with_a_two_hander() {
        let class: Class =
            serde_json::from_value(json!({"weapons": ["staff"], "offhands": ["orb"]})).unwrap();
        assert_eq!(holds(&class, "", 20), ("staff".into(), "none".into()));
    }

    #[test]
    fn starting_gear_comes_before_a_specialization_asks_for_anything() {
        let mut class = armed_class();
        class.starting_gear.weapon = "maul".into();
        class.starting_gear.offhand = "axe".into();
        for (spec, main, off) in [
            ("", "maul", "none"),
            ("free", "maul", "none"),
            ("wall", "sword", "shield"),
            ("great", "greatsword", "none"),
        ] {
            assert_eq!(
                holds(&class, spec, 20),
                (main.to_string(), off.to_string()),
                "{spec:?}"
            );
        }
        class.starting_gear.weapon = "axe".into();
        class.starting_gear.offhand = "none".into();
        assert_eq!(holds(&class, "", 20), ("axe".into(), "none".into()));
        class.starting_gear.weapon = String::new();
        class.starting_gear.offhand = "axe".into();
        assert_eq!(holds(&class, "", 20), ("sword".into(), "axe".into()));
        class.starting_gear.weapon = "banana".into();
        class.starting_gear.offhand = String::new();
        assert_eq!(holds(&class, "", 20).0, "sword");
    }

    #[test]
    fn gear_is_nothing_for_a_class_that_holds_nothing() {
        assert_eq!(holds(&Class::default(), "", 20), (String::new(), String::new()));
    }

    #[test]
    fn a_casters_weapon_gives_spell_power_in_place_of_its_swing() {
        let staff = Item {
            slot: "twoHand".into(),
            weapon_type: "staff".into(),
            quality: "common".into(),
            item_level: 5,
            ..Item::default()
        };
        let mut mage = Class {
            primary_stats: vec!["intellect".into()],
            ..Class::default()
        };
        let wearing = |class: &Class| {
            let mut u = Unit::new(1, wanderdelve_rules::combat::plain(100.0), 100.0);
            u.fighter = Some(crate::unit::Fighter {
                class: Some(Arc::new(class.clone())),
                ..crate::unit::Fighter::default()
            });
            equip(&mut u, std::slice::from_ref(&staff));
            (geared(&u).spell_power - u.base.spell_power, u.base.weapon.speed)
        };
        let power = as_held(&staff, true).spell_power();
        assert!(power > 0.0 && staff.spell_power() == 0.0, "{power}");
        assert_eq!(wearing(&mage), (power, 0.0), "the mage casts through it");
        mage.primary_stats = vec!["agility".into(), "intellect".into()];
        let (sp, speed) = wearing(&mage);
        assert!(sp == 0.0 && speed > 0.0, "agility first swings it: {sp} {speed}");
    }

    #[test]
    fn entering_with_nothing_holds_nothing() {
        let look = wear_gear(&json!({"height": 6}), &[], false).unwrap();
        assert_eq!(look["weapon"], "none");
        assert_eq!(look["offhand"], "none");
        assert_eq!(look["height"], 6);
        let mut u = Unit::new(1, wanderdelve_rules::combat::plain(100.0), 100.0);
        equip(&mut u, &[]);
        assert_eq!(geared(&u).other("armor"), 0.0);
    }

    #[test]
    fn armor_look_is_the_slots_with_a_model() {
        let item = |slot: &str, armor: &str, colors: &[&str]| Item {
            slot: slot.into(),
            armor_type: armor.into(),
            colors: colors.iter().map(|c| c.to_string()).collect(),
            ..Item::default()
        };
        let got = armor_look(&[
            item("chest", "leather", &["#111111", "#222222"]),
            item("wrists", "leather", &[]),
            item("back", "", &[]),
            item("finger", "", &[]),
        ]);
        assert_eq!(got.len(), 1);
        let chest = &got["chest"];
        assert_eq!((chest.r#type.as_str(), chest.style.as_str()), ("leather", "fine"));
        assert_eq!(chest.colors[1], "#222222");
    }

    #[test]
    fn entering_keeps_a_weapon_the_look_came_with() {
        let came = json!({"weapon": "maul"});
        let look = wear_gear(&came, &[], holds_own_weapon(&came)).unwrap();
        assert_eq!(look["weapon"], "maul");
        assert!(look.get("offhand").is_none());
    }

    #[test]
    fn a_creature_body_holds_nothing() {
        assert!(wear_gear(&json!({"body": "wolf"}), &[], false).is_none());
    }

    #[test]
    fn only_some_specializations_hold_a_weapon_in_the_off_hand() {
        let mut class = armed_class();
        class.offhands = vec!["shield".into()];
        class.specializations[2].offhands = Some(vec!["axe".into(), "shield".into()]);
        assert_eq!(holds(&class, "twin", 20).1, "axe");
        assert_eq!(holds(&class, "free", 20).1, "shield");
        class.specializations[2].offhands_level = 20;
        assert_eq!(holds(&class, "twin", 19).1, "none");
    }

    #[test]
    fn wielding_names_how_gear_is_held() {
        let it = |slot: &str, kind: &str| Item {
            slot: slot.into(),
            weapon_type: kind.into(),
            ..Item::default()
        };
        assert_eq!(
            wielding(&[it("mainHand", "sword"), it("offHand", "sword")]),
            ["oneHanded", "dual"]
        );
        assert_eq!(
            wielding(&[it("mainHand", "sword"), it("offHand", "shield")]),
            ["oneHanded", "shield"]
        );
        assert_eq!(wielding(&[it("twoHand", "maul")]), ["twoHanded"]);
        assert!(wielding(&[]).is_empty());
    }
}
