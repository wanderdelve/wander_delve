//! What every class has, besides its own:
//!   - Homeward, an ability that takes a character home. It has no effects of its own, and the
//!     game server moves the character when it's let go.
//!   - Stealth, an ability and its status. Using it again ends it, which is the combat's doing.
//!   - Quick Stealth, a passive that makes Stealth less slow from its level on.
//!   - Resting, a status the game server puts on a character in a rest area.
//!   - Sitting, which a character has while it sits out of combat. It does nothing but sit it down.
//!   - Ghost, which a character has while it's a ghost.
//!   - Spirit Weakness, from coming back to life at a spirit healer.
//!   - The solo buffs, which a character has in a dungeon for one: two of Lone Guard (toughness),
//!     Lone Mender (healing) and Lone Blade (damage, sized apart for tanks and healers), skipping
//!     the one for its own specialization's role.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{Ability, Class, Passive, Status};

pub const HOMEWARD_ID: &str = "homeward";
/// The id of both the ability and the status it puts on.
pub const STEALTH_ID: &str = "stealth";
pub const RESTING_ID: &str = "resting";
pub const SITTING_ID: &str = "sitting";
pub const GHOST_ID: &str = "ghost";
pub const WEAKNESS_ID: &str = "spiritWeakness";
pub const SOLO_TOUGHNESS_ID: &str = "soloToughness";
pub const SOLO_HEALING_ID: &str = "soloHealing";
pub const SOLO_DAMAGE_TANK_ID: &str = "soloDamageTank";
pub const SOLO_DAMAGE_HEALER_ID: &str = "soloDamageHealer";
/// Every solo buff.
pub const SOLO_IDS: [&str; 4] = [
    SOLO_TOUGHNESS_ID,
    SOLO_HEALING_ID,
    SOLO_DAMAGE_TANK_ID,
    SOLO_DAMAGE_HEALER_ID,
];

/// The solo buffs a character whose specialization has `role` gets in a dungeon for one: the two
/// that stand in for the roles it hasn't. One with no role counts as a damage dealer.
pub fn solo_buffs(role: &str) -> [&'static str; 2] {
    match role {
        "tank" => [SOLO_HEALING_ID, SOLO_DAMAGE_TANK_ID],
        "healer" => [SOLO_TOUGHNESS_ID, SOLO_DAMAGE_HEALER_ID],
        _ => [SOLO_TOUGHNESS_ID, SOLO_HEALING_ID],
    }
}

/// The builtin abilities, statuses and passives every class gets (data/stock/builtins.json).
const BUILTINS_JSON: &str = include_str!("../../../../data/stock/builtins.json");

#[derive(Deserialize, Default)]
#[serde(default)]
struct Builtins {
    abilities: Vec<Ability>,
    statuses: Vec<Status>,
    passives: Vec<Passive>,
}

static BUILTINS: LazyLock<Builtins> =
    LazyLock::new(|| serde_json::from_str(BUILTINS_JSON).expect("builtins.json reads"));

impl Class {
    /// Gives a class what every class has, in place of any of its own with the same ids.
    pub fn with_builtins(&mut self) {
        for a in &BUILTINS.abilities {
            self.abilities.retain(|o| o.id != a.id);
            self.abilities.push(a.clone());
        }
        for s in &BUILTINS.statuses {
            self.statuses.retain(|o| o.id != s.id);
            self.statuses.push(s.clone());
        }
        for p in &BUILTINS.passives {
            self.passives.retain(|o| o.status != p.status);
            self.passives.push(p.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::BUILTINS;

    #[test]
    fn with_builtins_replaces_a_classs_own() {
        let mut c = Class {
            abilities: vec![
                Ability {
                    id: "strike".into(),
                    ..Ability::default()
                },
                Ability {
                    id: HOMEWARD_ID.into(),
                    name: "Mine".into(),
                    ..Ability::default()
                },
            ],
            statuses: vec![Status {
                id: RESTING_ID.into(),
                name: "Mine".into(),
                ..Status::default()
            }],
            ..Class::default()
        };
        c.with_builtins();
        assert!(
            c.abilities.len() == 1 + BUILTINS.abilities.len()
                && c.abilities[0].id == "strike"
                && c.abilities[1].name == "Homeward"
                && c.abilities[1].cast_time == 10.0,
            "got {:?}",
            c.abilities
        );
        assert!(
            c.statuses.len() == BUILTINS.statuses.len()
                && c.status(RESTING_ID).unwrap().name == "Resting"
                && c.status(SITTING_ID).is_some()
                && c.status(GHOST_ID).is_some()
                && c.status(WEAKNESS_ID).is_some(),
            "got {:?}",
            c.statuses
        );
        assert!(
            c.knows(c.ability(HOMEWARD_ID).unwrap(), 1, &Build::default()),
            "a level 1 character should know Homeward"
        );
    }

    #[test]
    fn every_class_can_stealth_and_moves_faster_in_it_from_level_30() {
        let mut c = Class::default();
        c.with_builtins();
        c.with_builtins();
        assert!(c.knows(c.ability(STEALTH_ID).unwrap(), 1, &Build::default()));
        assert!(c.held_from(29, &Build::default()).is_empty());
        assert_eq!(
            c.held_from(30, &Build::default()),
            ["quickStealth"],
            "once, at level 30"
        );
    }
}
