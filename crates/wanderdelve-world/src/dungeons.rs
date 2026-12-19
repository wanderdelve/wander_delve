//! The dungeons a World has: its own and those of the packages it needs. A dungeon is a small space
//! of its own, not a Land. It borrows the outside of the Land it stands in, at that Land's
//! coordinates, and keeps what's placed in it itself.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::creatures::{Placed, read_placed};
use crate::source::Source;

/// A dungeon, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Dungeon {
    /// Its id as the World names it, another package's `<slug>:<id>`.
    pub id: String,
    pub name: String,
    /// The continent whose terrain, water, trees and objects are its outside.
    pub land: String,
    /// The structures placed on that continent that aren't there in the dungeon, by id.
    pub replaces: Vec<String>,
    /// The levels it's for, lowest and highest.
    pub levels: [i64; 2],
    /// The most characters in one copy of it.
    pub players: i64,
    /// How far you see in it, in feet, where it's less than you would outside.
    pub sight_ft: Option<f64>,
    /// The ways in and out of it.
    pub ways: Vec<Way>,
    /// The mobs and NPCs placed in it, each one's continent the dungeon's id.
    pub placed: Vec<Placed>,
}

/// A way into a dungeon and out of it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Way {
    /// Walked through, each end bringing you out at the other.
    Portal {
        id: String,
        /// Its end in the dungeon.
        inside: End,
        /// Its end in the world.
        world: WorldEnd,
    },
}

impl Way {
    pub fn id(&self) -> &str {
        match self {
            Way::Portal { id, .. } => id,
        }
    }
}

/// An end of a portal: where it stands, `[x, y, z]` in feet, and the way you face coming out of
/// it, in radians.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct End {
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
}

/// A portal's end in the world, on a continent: the dungeon's own Land where it names none.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WorldEnd {
    #[serde(default)]
    pub land: String,
    #[serde(flatten)]
    pub end: End,
}

/// A dungeon's `dungeon.json`.
#[derive(Deserialize)]
struct Kept {
    #[serde(default)]
    name: String,
    land: String,
    #[serde(default)]
    replaces: Vec<String>,
    levels: [i64; 2],
    players: i64,
    sight: Option<f64>,
    ways: Vec<Way>,
}

/// The World's dungeons, by id. One that doesn't read is left out, with a warning.
pub(crate) fn read_dungeons(
    source: &Source,
    creatures: &dyn Fn(&str) -> bool,
    npcs: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, Dungeon> {
    let mut out = BTreeMap::new();
    for of in &source.dungeons {
        let kept: Kept = match serde_json::from_value(of.settings.clone().into()) {
            Ok(kept) => kept,
            Err(e) => {
                tracing::warn!("worlds: skipping dungeon {}: {e}", of.id);
                continue;
            }
        };
        let land = source.as_seen(&of.slug, &kept.land);
        let mut ways = kept.ways;
        for Way::Portal { world, .. } in &mut ways {
            world.land = match world.land.is_empty() {
                true => land.clone(),
                false => source.as_seen(&of.slug, &world.land),
            };
        }
        let placed = read_placed(&of.id, source.dungeon_records(&of.id, "spawns"), creatures, npcs);
        out.insert(
            of.id.clone(),
            Dungeon {
                id: of.id.clone(),
                name: kept.name,
                land,
                replaces: kept.replaces,
                levels: [
                    kept.levels[0].min(kept.levels[1]),
                    kept.levels[0].max(kept.levels[1]),
                ],
                players: kept.players,
                sight_ft: kept.sight,
                ways,
                placed,
            },
        );
    }
    out
}
