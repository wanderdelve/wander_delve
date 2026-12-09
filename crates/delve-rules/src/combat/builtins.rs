//! What every class has, besides its own:
//!   - Homeward, an ability that takes a character home. It has no effects of its own, and the
//!     game server moves the character when it's let go.
//!   - Resting, a status the game server puts on a character in a rest area.
//!   - Sitting, which a character has while it sits out of combat. It does nothing but sit it down.
//!   - Ghost, which a character has while it's a ghost.
//!   - Spirit Weakness, from coming back to life at a spirit healer.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{Ability, Class, Status};

pub const HOMEWARD_ID: &str = "homeward";
pub const RESTING_ID: &str = "resting";
pub const SITTING_ID: &str = "sitting";
pub const GHOST_ID: &str = "ghost";
pub const WEAKNESS_ID: &str = "spiritWeakness";

/// The builtin abilities every class gets (data/stock/builtins.json, the client's
/// abilities/builtins.json).
const BUILTINS_JSON: &str = include_str!("../../../../data/stock/builtins.json");

#[derive(Deserialize, Default)]
#[serde(default)]
struct Builtins {
    abilities: Vec<Ability>,
    statuses: Vec<Status>,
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
            c.abilities.len() == 2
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
}
