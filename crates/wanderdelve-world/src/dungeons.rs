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
        /// The pattern its light moves in.
        #[serde(default)]
        pattern: Pattern,
        /// Its light's color, or None for its dungeon's usual one.
        #[serde(default)]
        color: Option<Color>,
    },
}

/// The pattern a portal's light moves in, by its name in kebab case.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pattern {
    WellingFog,
    OpeningClouds,
    PoolRings,
    SlowBreath,
    DrawnThreads,
    #[default]
    DeepWell,
    RisingMotes,
    InkVeins,
}

impl Pattern {
    /// Every pattern and its name.
    pub const ALL: [(Pattern, &str); 8] = [
        (Pattern::WellingFog, "welling-fog"),
        (Pattern::OpeningClouds, "opening-clouds"),
        (Pattern::PoolRings, "pool-rings"),
        (Pattern::SlowBreath, "slow-breath"),
        (Pattern::DrawnThreads, "drawn-threads"),
        (Pattern::DeepWell, "deep-well"),
        (Pattern::RisingMotes, "rising-motes"),
        (Pattern::InkVeins, "ink-veins"),
    ];
}

/// A color, red, green and blue, written `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Color(pub [u8; 3]);

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(text: String) -> Result<Color, String> {
        let digits = text
            .strip_prefix('#')
            .filter(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()));
        let number = digits.and_then(|d| u32::from_str_radix(d, 16).ok());
        let [_, r, g, b] = number
            .ok_or_else(|| format!("{text} isn't a color such as #1aada8"))?
            .to_be_bytes();
        Ok(Color([r, g, b]))
    }
}

impl Dungeon {
    /// The usual color of its portals: teal for one player, blue for up to 5 and red for more.
    pub fn color(&self) -> Color {
        Color(match self.players {
            ..=1 => [26, 173, 168],
            2..=5 => [84, 125, 255],
            _ => [235, 41, 36],
        })
    }
}

impl Way {
    pub fn id(&self) -> &str {
        match self {
            Way::Portal { id, .. } => id,
        }
    }
}

/// An end of a portal, an upright opening: where the middle of its foot is, `[x, y, z]` in feet,
/// the way you face coming out of it, in radians, and its size, in feet.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct End {
    pub at: [f64; 3],
    #[serde(default)]
    pub yaw: f64,
    #[serde(default = "usual_width")]
    pub width: f64,
    #[serde(default = "usual_height")]
    pub height: f64,
}

fn usual_width() -> f64 {
    8.0
}

fn usual_height() -> f64 {
    10.0
}

/// How far in front of a portal you come out of it, in feet: clear of it, so you don't go
/// straight back.
pub const CLEAR_FT: f64 = 4.0;

/// How near a portal your middle comes as you go into it, in feet.
const INTO_FT: f64 = 1.0;

/// How far under a portal's foot or over its top you can be and still go through it, in feet, as
/// where the ground slopes or you jump.
const OVER_FT: f64 = 3.0;

impl End {
    /// An end at `at` facing `yaw`, of the usual size.
    pub fn new(at: [f64; 3], yaw: f64) -> End {
        End {
            at,
            yaw,
            width: usual_width(),
            height: usual_height(),
        }
    }

    /// Where you stand as you come out of it.
    pub fn clear(&self) -> [f64; 3] {
        let [x, y, z] = self.at;
        [x + CLEAR_FT * self.yaw.sin(), y, z + CLEAR_FT * self.yaw.cos()]
    }

    /// Where a step from `from` to `to` stops when it goes into this and it's shut: at its surface,
    /// as far along it as the step went. None for a step that doesn't.
    pub fn stops(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
        if !self.goes_in(from, to) {
            return None;
        }
        // A little short, so the next step is from in front of it too.
        const SHORT_FT: f64 = 0.05;
        let (sin, cos) = self.yaw.sin_cos();
        let ahead = (to[0] - self.at[0]) * sin + (to[2] - self.at[2]) * cos;
        let back = INTO_FT + SHORT_FT - ahead;
        Some([to[0] + back * sin, to[1], to[2] + back * cos])
    }

    /// Whether a step from `from` to `to`, the feet's places, goes into it, from its front.
    pub fn goes_in(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let (sin, cos) = self.yaw.sin_cos();
        // How far in front of it, and how far to its side.
        let place = |p: [f64; 3]| {
            let (x, z) = (p[0] - self.at[0], p[2] - self.at[2]);
            (x * sin + z * cos - INTO_FT, x * cos - z * sin)
        };
        let ((was, side), (is, to_side)) = (place(from), place(to));
        if was <= 0.0 || is > 0.0 {
            return false;
        }
        let along = was / (was - is);
        let side = side + (to_side - side) * along;
        let up = from[1] + (to[1] - from[1]) * along - self.at[1];
        side.abs() <= self.width / 2.0 && (-OVER_FT..=self.height + OVER_FT).contains(&up)
    }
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

/// Between a dungeon's id and its copy's number in the key of a copy of it, which the game gives
/// where it gives a continent's. No id has one.
pub const COPY_MARK: char = '~';

/// The place a key means: a copy's dungeon, or the continent itself.
pub fn place_of(key: &str) -> &str {
    key.split_once(COPY_MARK).map_or(key, |(dungeon, _)| dungeon)
}

/// The World's dungeons, by id, without who stands in them. One that doesn't read is left out, with
/// a warning.
pub fn dungeons_in(source: &Source) -> BTreeMap<String, Dungeon> {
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
                placed: Vec::new(),
            },
        );
    }
    out
}

/// The World's dungeons, by id, with the mobs and NPCs in them.
pub(crate) fn read_dungeons(
    source: &Source,
    creatures: &dyn Fn(&str) -> bool,
    npcs: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, Dungeon> {
    let mut out = dungeons_in(source);
    for (id, dungeon) in &mut out {
        dungeon.placed = read_placed(id, source.dungeon_records(id, "spawns"), creatures, npcs);
    }
    out
}
